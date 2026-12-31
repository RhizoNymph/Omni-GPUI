//! Compact browser host for the gallery. No GPUI, WebGL or GPU allocation.
//! The registry, session, document format, command guards and mixer are shared.
#[path = "../../../src/apps.rs"]
mod apps;
#[path = "../../../src/audio.rs"]
pub mod audio;
#[cfg(target_family = "wasm")]
#[path = "../../../src/store.rs"]
mod store;

use omni::{Address, Capabilities, Connector, Memory, Record, Session, Spec, Task, media::Change};
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Action {
    Select {
        id: String,
    },
    Undo,
    Retry,
    Set {
        field: String,
        value: i32,
    },
    Compose {
        field: String,
        original: String,
        value: String,
    },
    Invoke {
        command: String,
    },
    Pattern {
        field: String,
        change: Change,
    },
}

trait Host {
    fn view(&self, tab: usize) -> omni::Result<Value>;
    fn apply(&mut self, action: Action) -> omni::Result<()>;
    fn samples(&self, field: &str) -> omni::Result<Vec<f32>>;
}

struct Browser<R> {
    session: Session<R>,
    source: Box<dyn Connector<R>>,
    temporary: bool,
}

struct Open;
impl apps::Target for Open {
    type Output = Demo;
    fn build<R: Record>(self, spec: Spec<R>, seed: Vec<R>) -> omni::Result<Demo> {
        let (source, temporary): (Box<dyn Connector<R>>, bool) = {
            #[cfg(target_family = "wasm")]
            if web_sys::window()
                .and_then(|w| w.local_storage().ok().flatten())
                .is_some()
            {
                (
                    Box::new(store::Local {
                        key: format!("omni.{}", spec.key),
                    }),
                    false,
                )
            } else {
                (Box::new(Memory(None)), true)
            }
            #[cfg(not(target_family = "wasm"))]
            (Box::new(Memory(None)), true)
        };
        let session = Session::connect(spec.check(Capabilities::FULL)?, seed, source.as_ref())?;
        Ok(Demo(Box::new(Browser {
            session,
            source,
            temporary,
        })))
    }
}

impl<R: Record> Browser<R> {
    fn selected(&self) -> omni::Result<u64> {
        self.session.selected().ok_or_else(|| "No records".into())
    }
    fn sequence(&self, field: &str) -> omni::Result<&Task<R>> {
        self.session
            .app()
            .tasks()
            .find(|t| matches!(t,Task::Sequence{key,..} if *key==field))
            .ok_or_else(|| "Unknown pattern".into())
    }
    fn task(&self, task: &Task<R>, row: &R) -> omni::Result<Value> {
        let s = &self.session;
        let app = s.app();
        let mut data = match *task {
            Task::Browse => {
                json!({"rows":s.rows().iter().map(|r|json!([r.id().to_string(),r.label()])).collect::<Vec<_>>() })
            }
            Task::Lookup { fields, open } => {
                let columns = fields
                    .iter()
                    .map(|key| {
                        if let Ok(q) = app.quantity(key) {
                            Ok(json!([q.label, q.scale.unit]))
                        } else {
                            app.text(key).map(|p| json!([p.label, ""]))
                        }
                    })
                    .collect::<omni::Result<Vec<_>>>()?;
                let rows = s
                    .rows()
                    .iter()
                    .map(|r| {
                        let mut cells = vec![json!(r.id().to_string()), json!(r.label())];
                        for key in fields {
                            cells.push(if let Ok(q) = app.quantity(key) {
                                json!((q.get)(r))
                            } else {
                                json!((app.text(key)?.get)(r))
                            });
                        }
                        Ok(cells)
                    })
                    .collect::<omni::Result<Vec<_>>>()?;
                json!({"columns":columns,"rows":rows,"open":open})
            }
            Task::Compare { field, open } => {
                let q = app.quantity(field)?;
                json!({"unit":q.scale.unit,"open":open,"rows":s.rows().iter().map(|r|json!([r.id().to_string(),r.label(),(q.get)(r)])).collect::<Vec<_>>()})
            }
            Task::Inspect(k) | Task::Adjust(k) => {
                let q = app.quantity(k)?;
                json!({"label":q.label,"value":(q.get)(row),"unit":q.scale.unit,"step":q.scale.step,"min":q.scale.min,"max":q.scale.max})
            }
            Task::Trend {
                label,
                unit,
                samples,
            } => json!({"label":label,"unit":unit,"values":samples(row)}),
            Task::Compose(k) | Task::Passage(k) | Task::Choose { field: k, .. } => {
                let p = app.text(k)?;
                let options = if let Task::Choose { options, .. } = task {
                    *options
                } else {
                    &[]
                };
                json!({"label":p.label,"value":(p.get)(row),"options":options})
            }
            Task::History { events, .. } => json!({"events":events(row)}),
            Task::Invoke(k) => {
                let cmd = app.command(k)?;
                json!({"label":cmd.label,"reason":(cmd.available)(row).err()})
            }
            Task::Sequence { get, .. } => json!({"tracks":get(row).tracks}),
        };
        let (kind, key) = task.identity();
        data["kind"] = json!(kind);
        data["key"] = json!(key);
        Ok(data)
    }
}

impl<R: Record> Host for Browser<R> {
    fn view(&self, tab: usize) -> omni::Result<Value> {
        let s = &self.session;
        let app = s.app();
        let row = s.row(self.selected()?)?;
        let tab = app.tabs.get(tab).ok_or("Unknown tab")?;
        let mut groups = vec![];
        for g in &tab.groups {
            let tasks = g
                .tasks
                .iter()
                .map(|t| self.task(t, row))
                .collect::<omni::Result<Vec<_>>>()?;
            groups.push(json!({"label":g.label,"tasks":tasks}));
        }
        Ok(
            json!({"title":app.title,"id":row.id().to_string(),"name":row.label(),
            "tabs":app.tabs.iter().map(|t|[t.key,t.label]).collect::<Vec<_>>(),"groups":groups,
            "undo":s.history(),"revision":s.delivery().revision(),"status":format!("{:?}",s.delivery().status()),
            "temporary":self.temporary}),
        )
    }
    fn apply(&mut self, action: Action) -> omni::Result<()> {
        let id = self.selected()?;
        let at = |field| Address { row: id, field };
        match action {
            Action::Select { id } => self
                .session
                .select(id.parse().map_err(|_| "Invalid selection")?)?,
            Action::Undo => self.session.undo()?,
            Action::Retry => self.session.retry(),
            Action::Set { field, value } => self
                .session
                .set(at(self.session.app().quantity(&field)?.key), value)?,
            Action::Compose {
                field,
                original,
                value,
            } => {
                self.session
                    .compose(at(self.session.app().text(&field)?.key), &original, value)?
            }
            Action::Invoke { command } => self
                .session
                .invoke(id, self.session.app().command(&command)?.key)?,
            Action::Pattern { field, change } => {
                let Task::Sequence { key, .. } = *self.sequence(&field)? else {
                    unreachable!()
                };
                self.session.change_pattern(at(key), change)?;
            }
        }
        self.session.flush(self.source.as_mut());
        Ok(())
    }
    fn samples(&self, field: &str) -> omni::Result<Vec<f32>> {
        let r = self.session.row(self.selected()?)?;
        let Task::Sequence { get, tempo, .. } = *self.sequence(field)? else {
            unreachable!()
        };
        Ok(audio::mix(
            get(r),
            (self.session.app().quantity(tempo)?.get)(r),
        ))
    }
}

#[wasm_bindgen]
pub struct Demo(Box<dyn Host>);

#[wasm_bindgen]
impl Demo {
    #[wasm_bindgen(constructor)]
    pub fn new(key: &str) -> Result<Demo, String> {
        apps::resolve(key, Open)
    }
    pub fn view(&self, tab: usize) -> Result<String, String> {
        Ok(self.0.view(tab)?.to_string())
    }
    pub fn apply(&mut self, input: &str) -> Result<(), String> {
        self.0
            .apply(serde_json::from_str(input).map_err(|e| e.to_string())?)
    }
    pub fn samples(&self, field: &str) -> Result<Vec<f32>, String> {
        self.0.samples(field)
    }
    pub fn wav(&self, field: &str) -> Result<Vec<u8>, String> {
        Ok(audio::wav(&self.0.samples(field)?))
    }
}

#[test]
fn gallery_contracts() {
    for key in ["gridshift", "parcel", "letterpress", "relay", "pulse"] {
        let d = Demo::new(key).unwrap();
        for i in 0..d.0.view(0).unwrap()["tabs"].as_array().unwrap().len() {
            assert!(
                !d.0.view(i).unwrap()["groups"]
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
        }
    }
    let mut d = Demo::new("relay").unwrap();
    assert!(d.apply(r#"{"op":"invoke","command":"approve"}"#).is_err());
    d.apply(r#"{"op":"invoke","command":"run"}"#).unwrap();
    assert_eq!(d.0.view(0).unwrap()["revision"], 1);
    d.apply(r#"{"op":"undo"}"#).unwrap();
    assert_eq!(d.0.view(0).unwrap()["undo"], 0);
}
