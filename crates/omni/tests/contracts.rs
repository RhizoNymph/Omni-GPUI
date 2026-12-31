use omni::{delivery::*, *};
use proptest::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Row(u64, i32);
impl Record for Row {
    fn id(&self) -> u64 {
        self.0
    }
    fn label(&self) -> &str {
        "Row"
    }
}
fn spec() -> Spec<Row> {
    Spec {
        key: "test",
        title: "Model",
        version: 1,
        quantities: vec![Quantity {
            key: "gain",
            label: "Gain",
            scale: Scale {
                min: 0,
                max: 42,
                step: 1,
                unit: "dB",
            },
            get: |r| r.1,
            set: Some(|r, x| r.1 = x),
        }],
        prose: vec![],
        commands: vec![],
        tabs: vec![Tab {
            key: "main",
            label: "Main",
            groups: vec![Group {
                key: "audio",
                label: "Audio",
                tasks: vec![Task::Browse, Task::Adjust("gain")],
            }],
        }],
    }
}
fn session() -> Session<Row> {
    Session::connect(
        spec().check(Capabilities::FULL).unwrap(),
        vec![Row(11, 1), Row(22, 2)],
        &Memory(None),
    )
    .unwrap()
}
fn at(row: u64) -> Address {
    Address { row, field: "gain" }
}
#[test]
fn preserve_mixed_groups_on_wide_screens() {
    let mut app = spec();
    let tab = &mut app.tabs[0];
    let env = Environment {
        width: 1120,
        height: 760,
        touch: false,
        keyboard: true,
        text_percent: 100,
    };
    assert!(!tab.layout(env).split);
    let adjust = tab.groups[0].tasks.pop().unwrap();
    tab.groups.push(Group {
        key: "detail",
        label: "Detail",
        tasks: vec![adjust],
    });
    assert!(tab.layout(env).split);
    assert!(!tab.layout(Environment { width: 390, ..env }).split);
}
#[test]
fn rejects_bad_specs_and_data() {
    let mut bad = spec();
    bad.quantities[0].set = None;
    assert!(
        bad.check(Capabilities::FULL)
            .err()
            .unwrap()
            .contains("main/audio")
    );
    let mut bad = spec();
    bad.tabs[0].groups[0].tasks.push(Task::Compare {
        field: "gain",
        open: "dead",
    });
    assert!(bad.check(Capabilities::FULL).is_err());
    let mut bad = spec();
    bad.quantities[0].scale.step = 0;
    assert!(bad.check(Capabilities::FULL).is_err());
    for rows in [vec![Row(1, 0), Row(1, 0)], vec![Row(1, 43)]] {
        assert!(
            Session::connect(
                spec().check(Capabilities::FULL).unwrap(),
                rows,
                &Memory(None)
            )
            .is_err()
        )
    }
}
#[test]
fn one_gesture_one_change() {
    let mut s = session();
    let before = s.snapshot();
    let e = s.begin(at(11), 1).unwrap();
    assert!(s.begin(at(11), 2).is_err());
    for i in 0..100 {
        s.preview(e, i % 43).unwrap();
        assert_eq!(s.effective(11).unwrap().1, i % 43);
        assert_eq!(s.snapshot(), before);
        assert!(s.next_write().is_none());
    }
    s.commit(e).unwrap();
    assert!(s.commit(e).is_err());
    assert_eq!(s.history(), 1);
    let w = s.next_write().unwrap();
    assert!(s.next_write().is_none());
    s.undo().unwrap();
    assert_eq!(s.rows(), before.rows);
    assert!(s.acknowledge(w.ticket, Receipt::Saved));
    assert_eq!(s.delivery().status(), Status::Dirty);
    assert_eq!(s.next_write().unwrap().document.rows, before.rows);
}
proptest! {
    #[test]
    fn arbitrary_scales_are_monotone_and_idempotent(a in any::<i32>(), b in any::<i32>(),step in 1u32..10000,x in any::<i64>(),y in any::<i64>()){
        let min=a.min(b);let range=a.abs_diff(b)/step*step;
        prop_assume!(range>0);
        let s=Scale{min,max:(i64::from(min)+i64::from(range)) as i32,step,unit:"unit"};
        let v=s.snap(x);
        prop_assert!(s.contains(v));
        prop_assert_eq!(s.snap(v.into()),v);
        prop_assert!(s.snap(x.min(y))<=s.snap(x.max(y)));
        prop_assert!((0.0..=1.0).contains(&s.fraction(v)));
    }
    #[test]
    fn adaptation_never_loses_binding_or_keyboard(width in 0u32..5000,height in 0u32..3000,touch in any::<bool>(),keyboard in any::<bool>(),scale in 80u16..401){
        let env=Environment{width,height,touch,keyboard,text_percent:scale};
        let layout=env.layout(true);
        let task=Task::<Row>::Adjust("gain");
        prop_assert_eq!(layout.shortcuts,keyboard);
        prop_assert!(layout.body_width<=width);
        prop_assert_eq!(task.resolve(layout), if touch{View::Stepper}else{View::Scrub});
        prop_assert_eq!(task.identity(),("adjust","gain"));
        prop_assert_eq!(layout.split,width*100>=640*u32::from(scale.max(100)));
        prop_assert_eq!(layout.split,Environment{touch:!touch,keyboard:!keyboard,..env}.layout(true).split);
    }
    #[test]
    fn command_gesture_equivalence(values in prop::collection::vec(0..=42i32,1..120)){
        let mut a=session();let mut b=session();
        let e=a.begin(at(11),8).unwrap();
        for v in &values{a.preview(e,*v).unwrap()}
        a.commit(e).unwrap();b.set(at(11),*values.last().unwrap()).unwrap();
        prop_assert_eq!(a.history(),b.history());
        prop_assert_eq!(a.snapshot().encode().unwrap(),b.snapshot().encode().unwrap());
    }
}

// Deterministic simulation with independent reference state and a virtual transport.
// A seeded scheduler interleaves two input surfaces, interruptions, delayed
// completions, failures, duplicate replies, retries and undo.
fn simulate(seed: u64) -> Document<Row> {
    let mut rng = seed;
    let mut next = || {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        rng >> 32
    };
    let mut s = session();
    let mut model = [1, 2];
    let mut selected = 0usize;
    let mut history = Vec::new();
    let mut revision = 0;
    let mut edit: Option<(Edit, u64, i32)> = None;
    let mut disk = s.snapshot();
    let mut queue = std::collections::BTreeMap::new();
    let mut old = None;
    let mut outstanding = false;
    let mut failed = false;
    let mut snapshots = vec![model];
    for tick in 0..600_u64 {
        let value = (next() % 43) as i32;
        let addr = at([11, 22][selected]);
        let surface = next() % 2;
        let op = next() % 13;
        let mut publish = None;
        match op {
            0 | 1 if edit.is_none() => {
                edit = Some((s.begin(addr, surface).unwrap(), surface, model[selected]))
            }
            2 | 3 => {
                if let Some((e, _, v)) = &mut edit {
                    s.preview(*e, value).unwrap();
                    *v = value
                }
            }
            4 => {
                if let Some((e, _, v)) = edit.take() {
                    s.commit(e).unwrap();
                    publish = Some(v)
                }
            }
            5 => {
                s.interrupt(surface);
                if let Some((e, owner, _)) = edit
                    && owner == surface
                {
                    edit = None;
                    assert!(s.commit(e).is_err())
                }
            }
            6 => {
                selected = 1 - selected;
                s.select([11, 22][selected]).unwrap();
                if let Some((e, _, _)) = edit.take() {
                    assert!(s.preview(e, 0).is_err())
                }
            }
            7 => {
                let result = s.undo();
                if edit.is_none() && !history.is_empty() {
                    result.unwrap();
                    model = history.pop().unwrap();
                    revision += 1;
                    snapshots.push(model)
                } else {
                    assert!(result.is_err())
                }
            }
            8 | 9 if edit.is_none() => {
                s.set(addr, value).unwrap();
                publish = Some(value)
            }
            10 => {
                s.retry();
                failed = false
            }
            11 => {
                if let Some(t) = old {
                    assert!(!s.acknowledge(t, Receipt::Saved))
                }
            }
            _ => {
                assert!(s.set(addr, 43).is_err())
            }
        }
        if let Some(v) = publish
            && v != model[selected]
        {
            history.push(model);
            model[selected] = v;
            revision += 1;
            snapshots.push(model)
        }
        if let Some((write, success)) = queue.remove(&tick) {
            let w: Write<Row> = write;
            assert_eq!(disk.revision, w.expected);
            assert_eq!(
                w.document.rows.iter().map(|r| r.1).collect::<Vec<_>>(),
                snapshots[w.document.revision as usize]
            );
            if success {
                disk = w.document
            }
            assert!(s.acknowledge(
                w.ticket,
                if success {
                    Receipt::Saved
                } else {
                    Receipt::Failed
                }
            ));
            outstanding = false;
            failed = !success;
            old = Some(w.ticket);
        }
        let w = s.next_write();
        assert_eq!(
            w.is_some(),
            !outstanding && !failed && disk.revision < revision,
            "seed={seed} tick={tick}"
        );
        if let Some(w) = w {
            outstanding = true;
            queue.insert(tick + 1 + next() % 12, (w, next() % 4 != 0));
        }
        assert_eq!(s.delivery().durable(), disk.revision);
        assert_eq!(s.delivery().revision(), revision, "seed={seed} tick={tick}");
        assert_eq!(s.history(), history.len());
        assert_eq!(s.active().len(), usize::from(edit.is_some()));
        for (i, id) in [11, 22].into_iter().enumerate() {
            assert_eq!(s.row(id).unwrap().1, model[i], "seed={seed} tick={tick}");
            let visible = edit
                .filter(|_| i == selected)
                .map_or(model[i], |(_, _, v)| v);
            assert_eq!(
                s.effective(id).unwrap().1,
                visible,
                "seed={seed} tick={tick}"
            );
        }
    }
    s.snapshot()
}
#[test]
fn replayable_simulation() {
    if let Ok(seed) = std::env::var("OMNI_SEED") {
        let seed = seed.parse().unwrap();
        assert_eq!(simulate(seed), simulate(seed));
    } else {
        for seed in 0..128 {
            assert_eq!(simulate(seed), simulate(seed))
        }
    }
}
