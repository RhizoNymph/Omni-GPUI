//! Sample declarations. No declaration depends on GPUI or host APIs.
use omni::{Command, Group, Key, Prose, Quantity, Record, Scale, Spec, Tab, Task::*};
use serde::{Deserialize, Serialize};

#[path = "../projects/gridshift/mod.rs"]
pub mod gridshift;

#[path = "../projects/letterpress/mod.rs"]
pub mod letterpress;

#[path = "../projects/parcel/mod.rs"]
pub mod parcel;

#[path = "../projects/relay/mod.rs"]
pub mod relay;

#[path = "../projects/pulse/mod.rs"]
pub mod pulse;

/// Both the build planner and the live host use this registry.
pub trait Target {
    type Output;
    fn build<R: Record>(self, spec: Spec<R>, seed: Vec<R>) -> omni::Result<Self::Output>;
}
pub fn resolve<T: Target>(name: &str, target: T) -> omni::Result<T::Output> {
    fn bind<R: Record, T: Target>(
        name: &str,
        target: T,
        spec: Spec<R>,
        seed: Vec<R>,
    ) -> omni::Result<T::Output> {
        if spec.key != name {
            return Err(format!("Registry entry {name} does not match {}", spec.key));
        }
        target.build(spec, seed)
    }
    match name {
        "studio" => bind(name, target, studio(), tracks()),
        "inbox" => bind(name, target, inbox(), messages()),
        "gridshift" => bind(name, target, gridshift::spec(), gridshift::seed()),
        "letterpress" => bind(name, target, letterpress::spec(), letterpress::seed()),
        "parcel" => bind(name, target, parcel::spec(), parcel::seed()),
        "relay" => bind(name, target, relay::spec(), relay::seed()),
        "pulse" => bind(name, target, pulse::spec(), pulse::seed()),
        _ => Err(format!("Unknown application {name}")),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: u64,
    pub name: String,
    pub wave: i32,
    pub cutoff: i32,
    pub gain: i32,
    pub bypass: bool,
}
impl Record for Track {
    fn id(&self) -> u64 {
        self.id
    }
    fn label(&self) -> &str {
        &self.name
    }
}
pub const PERCENT: Scale = Scale {
    min: 0,
    max: 100,
    step: 1,
    unit: "%",
};

pub fn tracks() -> Vec<Track> {
    [
        (1, "Glass", 38, 62, 14),
        (2, "Ember", 58, 34, 24),
        (3, "Orbit", 23, 79, 8),
        (4, "Reed", 78, 48, 19),
    ]
    .into_iter()
    .map(|(id, name, wave, cutoff, gain)| Track {
        id,
        name: name.into(),
        wave,
        cutoff,
        gain,
        bypass: false,
    })
    .collect()
}

fn cycle(t: &Track) -> Vec<i32> {
    (0..96)
        .map(|i| {
            let phase = std::f64::consts::TAU * i as f64 / 95.;
            (t.cutoff
                + (16. * (2. * phase).sin() + 0.115 * f64::from(t.wave) * (5. * phase).sin())
                    .round() as i32)
                .clamp(0, 100)
        })
        .collect()
}

pub fn studio() -> Spec<Track> {
    Spec {
        key: "studio",
        title: "Studio",
        version: 1,
        quantities: vec![
            Quantity {
                key: "cutoff",
                label: "Base cutoff",
                scale: PERCENT,
                get: |t: &Track| t.cutoff,
                set: Some(|t, v| t.cutoff = v),
            },
            Quantity {
                key: "wave",
                label: "Wavetable",
                scale: PERCENT,
                get: |t| t.wave,
                set: Some(|t, v| t.wave = v),
            },
            Quantity {
                key: "gain",
                label: "Gain",
                scale: Scale {
                    max: 42,
                    unit: "dB",
                    ..PERCENT
                },
                get: |t| t.gain,
                set: Some(|t, v| t.gain = v),
            },
        ],
        commands: vec![
            toggle("bypass", "Bypass distortion", false),
            toggle("enable", "Enable distortion", true),
        ],
        prose: vec![Prose {
            key: "signal",
            label: "Signal path",
            get: |t| {
                if t.bypass {
                    "Bypassed · gain has no effect"
                } else {
                    "Distortion active"
                }
            },
            set: None,
        }],
        tabs: vec![
            Tab {
                key: "sound",
                label: "Sound",
                groups: vec![
                    Group {
                        key: "tracks",
                        label: "Tracks",
                        tasks: vec![Browse],
                    },
                    Group {
                        key: "filter",
                        label: "Filter",
                        tasks: vec![
                            Trend {
                                label: "Simulated cutoff · one cycle",
                                unit: "%",
                                samples: cycle,
                            },
                            Adjust("cutoff"),
                        ],
                    },
                    Group {
                        key: "tone",
                        label: "Tone",
                        tasks: vec![
                            Adjust("wave"),
                            Adjust("gain"),
                            Passage("signal"),
                            Invoke("bypass"),
                            Invoke("enable"),
                        ],
                    },
                ],
            },
            Tab {
                key: "compare",
                label: "Compare",
                groups: vec![Group {
                    key: "levels",
                    label: "Base cutoff by track",
                    tasks: vec![Compare {
                        field: "cutoff",
                        open: "sound",
                    }],
                }],
            },
        ],
    }
}
fn toggle(key: Key, label: Key, bypassed: bool) -> Command<Track> {
    Command {
        key,
        label,
        available: if bypassed {
            |t| {
                if t.bypass {
                    Ok(())
                } else {
                    Err("Already enabled".into())
                }
            }
        } else {
            |t| {
                if !t.bypass {
                    Ok(())
                } else {
                    Err("Already bypassed".into())
                }
            }
        },
        apply: |t| {
            t.bypass = !t.bypass;
            Ok(())
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub id: u64,
    pub author: String,
    pub incoming: String,
    pub reply: String,
    pub ready: bool,
}
impl Record for Message {
    fn id(&self) -> u64 {
        self.id
    }
    fn label(&self) -> &str {
        &self.author
    }
    fn validate(&self) -> omni::Result<()> {
        if self.ready && self.reply.trim().is_empty() {
            return Err("A ready reply must have text".into());
        }
        Ok(())
    }
}
pub fn messages() -> Vec<Message> {
    [
        (1, "Ada", "Could you share the notes from the workshop?"),
        (2, "Sam", "Are you free for a design review on Thursday?"),
    ]
    .into_iter()
    .map(|(id, author, text)| Message {
        id,
        author: author.into(),
        incoming: text.into(),
        reply: String::new(),
        ready: false,
    })
    .collect()
}
pub fn inbox() -> Spec<Message> {
    Spec {
        key: "inbox",
        title: "Replies",
        version: 1,
        quantities: vec![],
        prose: vec![
            Prose {
                key: "incoming",
                label: "Message",
                get: |m: &Message| &m.incoming,
                set: None,
            },
            Prose {
                key: "reply",
                label: "Reply",
                get: |m| &m.reply,
                set: Some(|m, text| {
                    m.reply = text;
                    m.ready = false
                }),
            },
            Prose {
                key: "state",
                label: "Status",
                get: |m| if m.ready { "Ready" } else { "Draft" },
                set: None,
            },
        ],
        commands: vec![Command {
            key: "mark",
            label: "Mark ready",
            available: |m| {
                if m.ready {
                    Err("Already ready".into())
                } else if m.reply.trim().is_empty() {
                    Err("Write a reply first".into())
                } else {
                    Ok(())
                }
            },
            apply: |m| {
                m.ready = true;
                Ok(())
            },
        }],
        tabs: vec![Tab {
            key: "respond",
            label: "Respond",
            groups: vec![
                Group {
                    key: "people",
                    label: "People",
                    tasks: vec![Browse],
                },
                Group {
                    key: "source",
                    label: "Incoming",
                    tasks: vec![Passage("incoming")],
                },
                Group {
                    key: "answer",
                    label: "Response",
                    tasks: vec![Compose("reply"), Passage("state"), Invoke("mark")],
                },
            ],
        }],
    }
}
