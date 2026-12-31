pub mod apps;
pub mod audio;
mod editor;
pub mod store;
pub mod ui;

use gpui::{App, Bounds, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size};
use omni::{Capabilities, Connector, Record, Session, Spec};
use std::borrow::Cow;
use store::Local;

/// Mount any checked declaration in the current GPUI application.
pub fn mount<R: Record>(
    cx: &mut App,
    spec: Spec<R>,
    seed: Vec<R>,
    source: Box<dyn Connector<R>>,
    touch: bool,
    paired: bool,
) -> omni::Result<()> {
    let app = spec.check(Capabilities::FULL)?;
    let session = Session::connect(app, seed, source.as_ref())?;
    cx.text_system()
        .add_fonts(vec![
            Cow::Borrowed(include_bytes!("../assets/IBMPlexSans-Regular.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/IBMPlexSerif-Regular.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/IBMPlexSans-SemiBold.ttf").as_slice()),
        ])
        .map_err(|e| e.to_string())?;
    let mut options = WindowOptions::default();
    if !cfg!(any(target_os = "android", target_family = "wasm")) {
        let bounds = Bounds::centered(None, size(px(1120.), px(760.)), cx);
        options.window_bounds = Some(WindowBounds::Windowed(bounds));
    }
    cx.open_window(options, move |w, cx| {
        cx.new(|cx| ui::Workspace::new(session, source, touch, paired, w, cx))
    })
    .detach_and_log_err(cx);
    Ok(())
}
struct LoadError(String);
impl Render for LoadError {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(0x171a20))
            .text_color(rgb(0xe1e6ee))
            .p_6()
            .child(format!(
                "Could not open this document. Your saved data was left intact. {}",
                self.0
            ))
    }
}
struct Host<'a> {
    cx: &'a mut App,
    source: Local,
    touch: bool,
    paired: bool,
}
impl apps::Target for Host<'_> {
    type Output = ();
    fn build<R: Record>(self, spec: Spec<R>, seed: Vec<R>) -> omni::Result<()> {
        mount(
            self.cx,
            spec,
            seed,
            Box::new(self.source),
            self.touch,
            self.paired,
        )
    }
}
fn application_key(inbox: bool) -> &'static str {
    if inbox {
        "inbox"
    } else {
        option_env!("OMNI_APP").unwrap_or("studio")
    }
}
fn gallery(cx: &mut App, source: Local, key: &str, touch: bool, paired: bool) {
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit()
        }
    })
    .detach();
    let result = apps::resolve(
        key,
        Host {
            cx,
            source,
            touch,
            paired,
        },
    );
    if let Err(error) = result {
        eprintln!("{error}");
        cx.open_window(WindowOptions::default(), |_, cx| {
            cx.new(|_| LoadError(error))
        })
        .detach_and_log_err(cx);
    }
    cx.activate(true)
}
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
pub fn desktop() {
    use std::{env, path::PathBuf};
    let dir = env::var_os("OMNI_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    PathBuf::from(env::var_os("HOME").expect("Set OMNI_DATA")).join(".local/share")
                })
                .join("omni-gpui")
        });
    let key = application_key(env::args().any(|arg| arg == "--inbox"));
    let touch = env::args().any(|arg| arg == "--touch");
    let pair = !env::args().any(|arg| arg == "--single");
    let source = Local::new(dir, key);
    gpui_platform::application().run(move |cx| gallery(cx, source, key, touch, pair));
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn web() {
    gpui_platform::web_init();
    let browser = web_sys::window().expect("browser");
    // All hosted demos share one cacheable Wasm binary. Use the final route
    // segment so a GitHub Pages project prefix or custom domain works too.
    let path = browser.location().pathname().unwrap_or_default();
    let key = if option_env!("OMNI_GALLERY").is_some() {
        path.trim_end_matches("/index.html")
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
    } else {
        application_key(browser.location().hash().unwrap_or_default() == "#inbox")
    }
    .to_owned();
    let touch = browser.navigator().max_touch_points() > 0;
    let source = Local {
        key: format!("omni.{key}"),
    };
    gpui_platform::application_with_web_backend(gpui_platform::WebBackendPreference::WebGl)
        .run(move |cx| gallery(cx, source, &key, touch, true));
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    use gpui_mobile::android::jni;
    jni::install_panic_hook();
    jni::init_platform(&app);
    if let Some(path) = app
        .external_data_path()
        .or_else(|| app.internal_data_path())
    {
        let _ = audio::EXPORT_DIR.set(path);
    }
    let key = application_key(false);
    let source = Local::new(app.internal_data_path().expect("private storage"), key);
    let host = jni::shared_platform().expect("Android platform");
    gpui::Application::with_platform(host.into_rc())
        .run(move |cx| gallery(cx, source, key, true, false));
}
