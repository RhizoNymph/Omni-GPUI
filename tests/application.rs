use omni::{Address, Capabilities, Connector, Memory, Session, delivery::Status};
use omni_gpui::{apps::*, store::Local};

fn target(field: &'static str) -> Address {
    Address { row: 1, field }
}

#[test]
fn read_only_and_guarded_actions_are_enforced_at_dispatch() {
    let mut session = Session::connect(
        inbox().check(Capabilities::FULL).unwrap(),
        messages(),
        &Memory(None),
    )
    .unwrap();
    assert!(session.invoke(1, "mark").is_err());
    assert!(
        session
            .compose(
                target("incoming"),
                &messages()[0].incoming,
                "overwrite".into()
            )
            .is_err()
    );
    assert_eq!(session.history(), 0);
    session
        .compose(target("reply"), "", "A😀B\nline 2".to_owned())
        .unwrap();
    session.invoke(1, "mark").unwrap();
    assert!(session.invoke(1, "mark").is_err());
    assert!(session.compose(target("reply"), "", "old".into()).is_err());
    assert!(session.row(1).unwrap().ready);
    assert_eq!(session.history(), 2);
    session.undo().unwrap();
    assert!(!session.row(1).unwrap().ready);
    assert_eq!(session.row(1).unwrap().reply, "A😀B\nline 2");
    assert!(
        inbox()
            .check(Capabilities {
                selection: true,
                composition: false
            })
            .is_err()
    );
}

#[test]
fn local_roundtrip_and_two_writer_conflict() {
    let dir = std::env::temp_dir().join(format!(
        "omni-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut local = Local::new(dir.clone(), "studio");
    let open = |source: &Local| {
        Session::connect(
            studio().check(Capabilities::FULL).unwrap(),
            tracks(),
            source,
        )
    };
    let mut a = open(&local).unwrap();
    let mut b = open(&local).unwrap();
    a.set(target("gain"), 17).unwrap();
    a.flush(&mut local);
    assert_eq!(a.delivery().status(), Status::Saved);
    b.set(target("gain"), 39).unwrap();
    b.flush(&mut local);
    assert_eq!(b.delivery().status(), Status::Conflict);
    b.retry();
    assert!(b.next_write().is_none());
    assert_eq!(b.row(1).unwrap().gain, 39);
    assert_eq!(open(&local).unwrap().snapshot(), a.snapshot());
    std::fs::write(&local.path, "broken").unwrap();
    assert!(open(&local).is_err());
    a.set(target("gain"), 18).unwrap();
    a.flush(&mut local);
    assert_eq!(a.delivery().status(), Status::Failed);
    assert_eq!(std::fs::read_to_string(&local.path).unwrap(), "broken");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn preview_and_telemetry_never_leak_into_snapshots() {
    let mut store = Memory(None);
    let mut session = Session::connect(
        studio().check(Capabilities::FULL).unwrap(),
        tracks(),
        &store,
    )
    .unwrap();
    let first = session.begin(target("cutoff"), 1).unwrap();
    let second = session.begin(target("wave"), 2).unwrap();
    session.preview(first, 77).unwrap();
    session.preview(second, 53).unwrap();
    session.commit(second).unwrap();
    session.flush(&mut store);
    assert_eq!(session.effective(1).unwrap().cutoff, 77);
    assert_eq!(store.load().unwrap().unwrap().rows[0].cutoff, 62);
    session.interrupt(1);
    assert_eq!(session.effective(1).unwrap().cutoff, 62);
    assert!(session.commit(first).is_err());
    assert_eq!(session.history(), 1);
    session.undo().unwrap();
    assert_eq!(session.rows(), tracks());
}
