//! Domain contracts for the five challenge applications, using the real edit path.
use omni::{Address, Capabilities, Environment, Memory, Record, Session, Spec, Task, View};
use omni_gpui::apps::{gridshift, letterpress, parcel};

fn open<R: Record>(spec: Spec<R>, rows: Vec<R>) -> Session<R> {
    Session::connect(spec.check(Capabilities::FULL).unwrap(), rows, &Memory(None)).unwrap()
}
fn at(row: u64, field: &'static str) -> Address {
    Address { row, field }
}

#[test]
fn every_site_has_a_solution_and_dispatch_conserves_energy() {
    let mut s = open(gridshift::spec(), gridshift::seed());
    let Task::Trend { samples, .. } = s.app().tabs[0].groups[1].tasks[0] else {
        panic!()
    };
    let margin = s.app().quantity("margin").unwrap().get;
    let peak = s.app().quantity("peak").unwrap().get;
    for id in 1..=4 {
        let baseline = samples(s.row(id).unwrap()).iter().sum::<i32>();
        assert!(s.invoke(id, "save").is_err());
        let mut solved = false;
        for shift in -10..=3 {
            s.set(at(id, "shift"), shift).unwrap();
            for battery in (0..=50).step_by(5) {
                s.set(at(id, "battery"), battery).unwrap();
                let site = s.row(id).unwrap();
                let curve = samples(site);
                assert_eq!(curve.len(), 24);
                assert_eq!(curve.iter().sum::<i32>(), baseline);
                assert_eq!(peak(site), *curve.iter().max().unwrap());
                assert_eq!(margin(site), 60 - peak(site));
                let valid = margin(site) >= 0;
                assert_eq!(s.invoke(id, "save").is_ok(), valid);
                solved |= valid;
                if valid {
                    assert!(s.invoke(id, "save").is_err());
                    s.undo().unwrap()
                }
            }
        }
        assert!(solved);
    }
}

#[test]
fn all_parcels_can_be_sealed_and_input_cannot_overpack() {
    let mut s = open(parcel::spec(), parcel::seed());
    let status = s.app().text("status").unwrap().get;
    let left = s.app().quantity("left").unwrap().get;
    let count = s.app().quantity("required").unwrap().get;
    assert_eq!(s.rows().len(), 512);
    for id in 1..=512 {
        let order = count(s.row(id).unwrap());
        let before = s.history();
        assert!(s.set(at(id, "packed"), order + 1).is_err());
        assert_eq!(s.history(), before);
        if left(s.row(id).unwrap()) > 0 {
            assert!(s.invoke(id, "seal").is_err());
            s.invoke(id, "fill").unwrap()
        }
        if status(s.row(id).unwrap()) != "Sealed" {
            s.invoke(id, "seal").unwrap()
        }
        assert!(s.invoke(id, "seal").is_err());
        s.set(at(id, "packed"), order - 1).unwrap();
        assert_eq!(
            status(s.row(id).unwrap()),
            if order > 1 { "Packing" } else { "New" }
        );
        s.undo().unwrap();
        assert_eq!(status(s.row(id).unwrap()), "Sealed");
    }
    let mut store = Memory(None);
    s.flush(&mut store);
    let reloaded = Session::connect(
        parcel::spec().check(Capabilities::FULL).unwrap(),
        vec![],
        &store,
    )
    .unwrap();
    assert_eq!(s.snapshot(), reloaded.snapshot());
}

#[test]
fn proof_counts_graphemes_and_invalidates_approval() {
    let mut s = open(letterpress::spec(), letterpress::seed());
    let caption = s.app().text("copy").unwrap().get;
    let state = s.app().text("state").unwrap().get;
    let room = s.app().quantity("room").unwrap().get;
    assert!(s.invoke(1, "approve").is_err());
    assert!(s.invoke(2, "approve").is_err());
    let original = caption(s.row(1).unwrap()).to_string();
    let exact = "e\u{301}🧑‍🚀".repeat(48);
    let over = format!("{exact}!");
    s.compose(at(1, "copy"), &original, over.clone()).unwrap();
    assert_eq!(room(s.row(1).unwrap()), -1);
    assert!(s.invoke(1, "approve").is_err());
    s.compose(at(1, "copy"), &over, exact).unwrap();
    assert_eq!(room(s.row(1).unwrap()), 0);
    s.invoke(1, "approve").unwrap();
    s.compose(at(1, "credit"), "Ana Ruiz", "Jules".into())
        .unwrap();
    assert_eq!(state(s.row(1).unwrap()), "In review");
    s.undo().unwrap();
    assert_eq!(state(s.row(1).unwrap()), "Approved");
    s.invoke(1, "clear").unwrap();
    assert_eq!(state(s.row(1).unwrap()), "In review");
}

#[test]
fn lookup_checks_keys_and_uses_the_allocated_region() {
    let spec = parcel::spec();
    let lookup = &spec.tabs[0].groups[0].tasks[0];
    for (width, expected) in [(390, View::Summaries), (720, View::Columns)] {
        let env = Environment {
            width,
            height: 720,
            keyboard: true,
            touch: true,
            text_percent: 100,
        };
        assert_eq!(lookup.resolve(spec.tabs[0].layout(env)), expected);
    }
    for (fields, open) in [
        (&[][..], "pack"),
        (&["left", "left"], "pack"),
        (&["absent"], "pack"),
        (&["left"], "missing"),
    ] {
        let mut bad = parcel::spec();
        bad.tabs[0].groups[0].tasks[0] = Task::Lookup { fields, open };
        assert!(bad.check(Capabilities::FULL).is_err());
    }
}

#[test]
fn compositions_are_derived_from_tasks_and_edges() {
    use omni::Composition::*;
    let mut alternate = gridshift::spec();
    alternate.key = "research";
    alternate.title = "Research";
    alternate.tabs[0].groups[1].key = "observations";
    alternate.tabs[0].groups[1].label = "Measurements";
    alternate.tabs[0].groups.reverse();
    assert_eq!(
        alternate
            .check(Capabilities::FULL)
            .unwrap()
            .composition("plan"),
        Some(Monitor {
            signal: "observations"
        })
    );
    let mut muted = gridshift::spec();
    muted.tabs[0].groups[1]
        .tasks
        .retain(|t| !matches!(t, Task::Trend { .. }));
    assert_eq!(
        muted.check(Capabilities::FULL).unwrap().composition("plan"),
        Some(Flow)
    );
    let mut orders = parcel::spec();
    orders.key = "assembly";
    orders.tabs[0].key = "jobs";
    orders.tabs[1].key = "finish";
    orders.tabs[0].groups[0].tasks[0] = Task::Lookup {
        fields: &["status", "left"],
        open: "finish",
    };
    let checked = orders.check(Capabilities::FULL).unwrap();
    for key in ["jobs", "finish"] {
        assert_eq!(
            checked.composition(key),
            Some(Worklist {
                list: "jobs",
                detail: "finish"
            })
        );
    }
    let mut read_only = parcel::spec();
    read_only.tabs[1].groups[1]
        .tasks
        .retain(|t| !matches!(t, Task::Invoke(_)));
    assert_eq!(
        read_only
            .check(Capabilities::FULL)
            .unwrap()
            .composition("queue"),
        Some(Flow)
    );
    let mut letters = letterpress::spec();
    letters.key = "manuscripts";
    assert_eq!(
        letters
            .check(Capabilities::FULL)
            .unwrap()
            .composition("edit"),
        Some(Manuscript { source: "story" })
    );
    let mut no_notes = letterpress::spec();
    no_notes.tabs[0].groups.remove(1);
    assert_eq!(
        no_notes
            .check(Capabilities::FULL)
            .unwrap()
            .composition("edit"),
        Some(Flow)
    );
}

#[test]
fn each_pane_plans_against_its_own_width_and_text_scale() {
    let env = |width, text_percent, touch| Environment {
        width,
        height: 700,
        text_percent,
        touch,
        keyboard: true,
    };
    let grid = gridshift::spec().check(Capabilities::FULL).unwrap();
    let jobs = parcel::spec().check(Capabilities::FULL).unwrap();
    let copy = letterpress::spec().check(Capabilities::FULL).unwrap();
    for touch in [true, false] {
        for width in [320, 390, 719, 720, 799, 800, 919, 920, 1120, 1440] {
            let pane = env(width, 100, touch);
            assert_eq!(
                grid.presentation("plan", pane).unwrap().secondary > 0,
                width >= 800
            );
            assert_eq!(
                jobs.presentation("queue", pane).unwrap().secondary > 0,
                width >= 920
            );
            assert_eq!(
                copy.presentation("edit", pane).unwrap().secondary > 0,
                width >= 720
            );
            assert_eq!(
                jobs.presentation("queue", pane),
                jobs.presentation("pack", pane)
            );
        }
    }
    assert_eq!(
        copy.presentation("edit", env(1120, 175, false))
            .unwrap()
            .secondary,
        0
    );
    assert!(
        grid.presentation("plan", env(1120, 100, true))
            .unwrap()
            .preview_capacity
            >= 4
    );
    assert_eq!(
        grid.presentation("plan", env(390, 100, true))
            .unwrap()
            .preview_capacity,
        1
    );
    assert!(
        jobs.presentation("queue", env(1120, 100, true))
            .unwrap()
            .layout
            .touch
    );
    assert!(jobs.presentation("bad", env(1120, 100, true)).is_none());
}

#[test]
fn approval_retains_the_proposing_agent_and_project() {
    use omni::Composition::*;
    use omni_gpui::apps::relay;
    let mut spec = relay::spec();
    spec.key = "renamed";
    let mut s = open(spec, relay::seed());
    assert_eq!(s.app().composition("work"), Some(Conversation));
    assert_eq!(s.app().composition("backlog"), Some(Flow));
    let Task::History {
        events: backlog, ..
    } = s.app().tabs[1].groups[1].tasks[0]
    else {
        panic!()
    };
    let draft = s.app().text("request").unwrap().get;
    let second = draft(s.row(2).unwrap()).to_owned();
    assert!(
        s.compose(at(1, "provider"), "Atlas", "Unknown".into())
            .is_err()
    );
    assert!(s.invoke(1, "approve").is_err());
    assert_eq!(s.history(), 0);
    s.invoke(1, "run").unwrap();
    assert_eq!(draft(s.row(1).unwrap()), "");
    assert!(s.invoke(1, "run").is_err());
    s.compose(at(1, "provider"), "Atlas", "Scout".into())
        .unwrap();
    s.select(2).unwrap();
    assert_eq!(draft(s.row(2).unwrap()), second);
    s.invoke(2, "run").unwrap();
    s.invoke(2, "deny").unwrap();
    assert!(backlog(s.row(2).unwrap()).is_empty());
    s.select(1).unwrap();
    s.invoke(1, "approve").unwrap();
    let approved = backlog(s.row(1).unwrap());
    assert_eq!(approved.len(), 1);
    assert_eq!(approved[0].author, "Trailhead · Atlas");
    assert!(approved[0].body.contains("implementation plan"));
    assert!(s.invoke(1, "approve").is_err());
    s.undo().unwrap();
    assert!(backlog(s.row(1).unwrap()).is_empty());
    s.invoke(1, "approve").unwrap();
    assert!(s.invoke(1, "run").is_err());
}

#[test]
fn pattern_edits_are_atomic_and_the_export_obeys_the_mixer() {
    use omni::media::Change::*;
    use omni_gpui::{
        apps::pulse,
        audio::{mix, wav},
    };
    let mut spec = pulse::spec();
    spec.key = "renamed";
    let mut s = open(spec, pulse::seed());
    assert_eq!(
        s.app().composition("song"),
        Some(omni::Composition::Sequencer)
    );
    let Task::Sequence { get, .. } = s.app().tabs[0].groups[2].tasks[0] else {
        panic!()
    };
    let blank = at(3, "pattern");
    let before = get(s.row(1).unwrap()).clone();
    for bad in [Hit(0, 16), Hit(4, 0), Mute(10), Solo(12)] {
        assert!(s.change_pattern(blank, bad).is_err());
    }
    assert_eq!(s.history(), 0);
    let silent = |samples: Vec<f32>| samples.iter().all(|v| *v == 0.);
    assert!(silent(mix(get(s.row(3).unwrap()), 90)));
    s.change_pattern(blank, Hit(0, 15)).unwrap();
    let bar = mix(get(s.row(3).unwrap()), 120);
    assert_eq!(bar.len(), 48000);
    assert!(bar[45000..].iter().any(|x| x.abs() > 0.01));
    // The final hit's tail wraps around the loop boundary.
    assert!(bar[..100].iter().any(|x| x.abs() > 0.001));
    let bytes = wav(&bar);
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    assert_eq!(bytes.len(), 96044);
    s.change_pattern(blank, Solo(1)).unwrap();
    assert!(silent(mix(get(s.row(3).unwrap()), 120)));
    s.undo().unwrap();
    s.change_pattern(blank, Mute(0)).unwrap();
    assert!(silent(mix(get(s.row(3).unwrap()), 120)));
    s.undo().unwrap();
    s.change_pattern(blank, Level(0, 100)).unwrap();
    assert_eq!(get(s.row(3).unwrap()).tracks[0].level, 100);
    s.change_pattern(blank, Clear).unwrap();
    assert!(silent(mix(get(s.row(3).unwrap()), 120)));
    s.undo().unwrap();
    assert!(get(s.row(3).unwrap()).tracks[0].steps[15]);
    assert_eq!(get(s.row(1).unwrap()), &before);
}

#[test]
fn sequencer_pages_depend_on_the_input_mode_and_available_width() {
    use omni_gpui::apps::pulse;
    let app = pulse::spec().check(Capabilities::FULL).unwrap();
    let task = &app.tabs[0].groups[2].tasks[0];
    for (width, touch, n) in [
        (355, false, 4),
        (356, false, 8),
        (390, false, 8),
        (390, true, 4),
        (450, true, 4),
        (450, false, 8),
        (830, true, 8),
        (900, true, 16),
        (895, false, 8),
        (896, false, 16),
        (1120, true, 16),
    ] {
        let env = Environment {
            width,
            height: 780,
            touch,
            keyboard: true,
            text_percent: 100,
        };
        let plan = app.presentation("song", env).unwrap();
        assert_eq!(task.resolve(plan.layout), View::StepGrid(n));
    }
    let mut spec = pulse::spec();
    spec.quantities[0].scale.min = 0;
    assert!(spec.check(Capabilities::FULL).is_err());
}
