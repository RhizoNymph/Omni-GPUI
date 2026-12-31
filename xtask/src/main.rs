//! Check the production declarations before packaging the selected host(s).
#[path = "../../src/apps.rs"]
mod apps;
use omni::{Capabilities, Environment, Record, Spec};
use std::{env, fmt::Write, fs, path::Path, process::Command};

struct Plan;
impl apps::Target for Plan {
    type Output = String;
    fn build<R: Record>(self, spec: Spec<R>, seed: Vec<R>) -> omni::Result<String> {
        let app = spec.check(Capabilities::FULL)?;
        let session = omni::Session::connect(app, seed, &omni::Memory(None))?;
        let app = session.app();
        let mut report = format!("{} · document version {}\n", app.title, app.version);
        for (name, width, touch, keyboard) in [
            ("wide", 1120, false, true),
            ("narrow", 390, false, true),
            ("phone", 390, true, false),
            ("tablet", 1000, true, true),
        ] {
            let env = Environment {
                width,
                height: 760,
                touch,
                keyboard,
                text_percent: 100,
            };
            for tab in &app.tabs {
                let plan = app.presentation(tab.key, env).unwrap();
                let layout = plan.layout;
                writeln!(
                    &mut report,
                    "{:?} · {} · second column {} px",
                    plan.kind,
                    plan.kind.reason(),
                    plan.secondary
                )
                .unwrap();
                writeln!(
                    &mut report,
                    "{name} / {}   collection_rail={} keyboard={} preview_capacity={}",
                    tab.key, layout.split, layout.shortcuts, plan.preview_capacity
                )
                .unwrap();
                for group in &tab.groups {
                    for task in &group.tasks {
                        let (kind, key) = task.identity();
                        writeln!(
                            &mut report,
                            "  {} / {} {} → {:?}",
                            group.key,
                            kind,
                            key,
                            task.resolve(layout)
                        )
                        .unwrap()
                    }
                }
            }
        }
        Ok(report)
    }
}

fn build(target: &str, dest: &Path, app: &str, release: bool) -> Result<(), String> {
    let mut cmd = match target {
        "desktop" => {
            let mut cmd = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
            cmd.args(["build", "--locked", "--bin", "omni-gpui"]);
            if release {
                cmd.arg("--release");
            }
            cmd
        }
        "web" | "android" => {
            let mut cmd = Command::new("bash");
            cmd.arg(format!("scripts/{target}.sh"))
                .env("OMNI_DIST", dest);
            if release {
                cmd.env("PROFILE", "release");
            }
            cmd
        }
        _ => return Err(format!("Unknown target {target}")),
    };
    cmd.env("OMNI_APP", app);
    if !cmd.status().map_err(|e| e.to_string())?.success() {
        return Err(format!("Build failed for {target}"));
    }
    if target == "desktop" {
        let folder = dest.join("desktop");
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let profile = if release { "release" } else { "debug" };
        let bin = format!("omni-gpui{}", env::consts::EXE_SUFFIX);
        let dir = env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into());
        fs::copy(Path::new(&dir).join(profile).join(&bin), folder.join(bin))
            .map_err(|e| e.to_string())?;
        fs::copy("assets/licenses/plex.txt", folder.join("plex.txt")).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let action = args.next().ok_or("Expected plan or dist")?;
    let mut app = "studio".to_string();
    let mut targets = "all".to_string();
    let mut release = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--app" => app = args.next().ok_or("Expected an application key")?,
            "--targets" => targets = args.next().ok_or("Expected desktop,web,android or all")?,
            "--release" => release = true,
            _ => return Err(format!("Unknown option {arg}")),
        }
    }
    if !app.starts_with(|c: char| c.is_ascii_lowercase())
        || !app
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(
            "Use a lowercase app key containing only letters, digits and underscores".into(),
        );
    }
    let report = apps::resolve(&app, Plan)?;
    if action == "plan" {
        print!("{report}");
        return Ok(());
    }
    if action != "dist" {
        return Err("Expected plan or dist".into());
    }
    env::set_current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap())
        .map_err(|e| e.to_string())?;
    let dest = Path::new("dist").join(&app);
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    fs::write(dest.join("plan.txt"), report).map_err(|e| e.to_string())?;
    if targets == "all" {
        targets = "desktop,web,android".into()
    }
    let mut errors = Vec::new();
    for target in targets.split(',') {
        match build(target, &dest, &app, release) {
            Ok(()) => println!("Built {target} under {}", dest.display()),
            Err(e) => errors.push(e),
        }
    }
    if !errors.is_empty() {
        return Err(errors.join(", "));
    }
    Ok(())
}
