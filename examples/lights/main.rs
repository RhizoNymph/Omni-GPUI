//! A complete desktop example with in-memory state. See docs/first-app.md.
mod app;

fn main() {
    gpui_platform::application().run(|cx| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        omni_gpui::mount(
            cx,
            app::spec(),
            app::seed(),
            Box::new(omni::Memory(None)),
            false,
            true,
        )
        .expect("invalid Lights declaration");
        cx.activate(true);
    });
}

#[test]
fn an_edit_is_scoped_to_one_lamp() {
    use omni::{Address, Capabilities, Memory, Session};
    let spec = app::spec().check(Capabilities::FULL).unwrap();
    let mut session = Session::connect(spec, app::seed(), &Memory(None)).unwrap();
    let original = session.snapshot().rows;
    session
        .set(
            Address {
                row: 1,
                field: "brightness",
            },
            80,
        )
        .unwrap();
    let edited = session.snapshot().rows;
    assert!(edited[0] != original[0] && edited[1] == original[1]);
    session.undo().unwrap();
    assert!(session.snapshot().rows == original);
}
