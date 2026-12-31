use omni::{Group, Quantity, Record, Scale, Spec, Tab, Task};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lamp {
    id: u64,
    name: String,
    brightness: i32,
}

impl Record for Lamp {
    fn id(&self) -> u64 {
        self.id
    }
    fn label(&self) -> &str {
        &self.name
    }
}

pub fn seed() -> Vec<Lamp> {
    vec![
        Lamp {
            id: 1,
            name: "Desk".into(),
            brightness: 60,
        },
        Lamp {
            id: 2,
            name: "Bedside".into(),
            brightness: 30,
        },
    ]
}

pub fn spec() -> Spec<Lamp> {
    Spec {
        key: "lights",
        title: "Lights",
        version: 1,
        quantities: vec![Quantity {
            key: "brightness",
            label: "Brightness",
            scale: Scale {
                min: 0,
                max: 100,
                step: 5,
                unit: "%",
            },
            get: |lamp| lamp.brightness,
            set: Some(|lamp, value| lamp.brightness = value),
        }],
        prose: vec![],
        commands: vec![],
        tabs: vec![Tab {
            key: "room",
            label: "Room",
            groups: vec![
                Group {
                    key: "lamps",
                    label: "Lamps",
                    tasks: vec![Task::Browse],
                },
                Group {
                    key: "light",
                    label: "Light level",
                    tasks: vec![Task::Adjust("brightness")],
                },
            ],
        }],
    }
}
