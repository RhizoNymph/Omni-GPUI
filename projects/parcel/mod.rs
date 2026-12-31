//! A large work queue with independent edits and reversible transitions.
use omni::{Command, Group, Prose, Quantity, Record, Scale, Spec, Tab, Task::*};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parcel {
    id: u64,
    code: String,
    route: String,
    item: String,
    required: i32,
    packed: i32,
    sealed: bool,
    note: String,
}
impl Record for Parcel {
    fn id(&self) -> u64 {
        self.id
    }
    fn label(&self) -> &str {
        &self.code
    }
    fn validate(&self) -> omni::Result<()> {
        if self.required < 1 || self.packed > self.required {
            return Err(format!("This order needs {} items", self.required));
        }
        if self.sealed && self.packed != self.required {
            return Err("The seal requires a full order".into());
        }
        Ok(())
    }
}
impl Parcel {
    fn remaining(&self) -> i32 {
        self.required - self.packed
    }
    fn status(&self) -> &str {
        if self.sealed {
            "Sealed"
        } else if self.remaining() == 0 {
            "Ready"
        } else if self.packed == 0 {
            "New"
        } else {
            "Packing"
        }
    }
}
pub fn seed() -> Vec<Parcel> {
    (1u64..=512)
        .map(|id| {
            let i = id as usize - 1;
            let required = if id == 512 {
                96
            } else {
                4 + ((i * 37 + 11) % 84) as i32
            };
            let packed = match id % 7 {
                2 | 4 => required,
                0 | 3 => required / 2,
                _ => 0,
            };
            Parcel {
                id,
                code: format!("P-{id:03}"),
                route: ["North", "Harbor", "East", "Mesa", "Airport"][i % 5].into(),
                item: [
                    "Ceramic cup",
                    "Linen apron",
                    "Enamel pin",
                    "Trail map",
                    "Pocket journal",
                    "Ink refill",
                ][i % 6]
                    .into(),
                required,
                packed,
                sealed: id % 7 == 4,
                note: String::new(),
            }
        })
        .collect()
}
pub fn spec() -> Spec<Parcel> {
    let count = Scale {
        min: 0,
        max: 96,
        step: 1,
        unit: "pcs",
    };
    Spec {
        key: "parcel",
        title: "Parcel",
        version: 1,
        quantities: vec![
            Quantity {
                key: "required",
                label: "Order",
                scale: count,
                get: |p| p.required,
                set: None,
            },
            Quantity {
                key: "packed",
                label: "Packed",
                scale: count,
                get: |p| p.packed,
                set: Some(|p, v| {
                    if p.packed != v {
                        p.sealed = false
                    }
                    p.packed = v
                }),
            },
            Quantity {
                key: "left",
                label: "Left",
                scale: count,
                get: Parcel::remaining,
                set: None,
            },
        ],
        prose: vec![
            Prose {
                key: "route",
                label: "Route",
                get: |p| &p.route,
                set: None,
            },
            Prose {
                key: "item",
                label: "Item",
                get: |p| &p.item,
                set: None,
            },
            Prose {
                key: "status",
                label: "Status",
                get: Parcel::status,
                set: None,
            },
            Prose {
                key: "note",
                label: "Packing note",
                get: |p| &p.note,
                set: Some(|p, v| p.note = v),
            },
        ],
        commands: vec![
            Command {
                key: "fill",
                label: "Pack remainder",
                available: |p| {
                    if p.remaining() == 0 {
                        Err("Order full".into())
                    } else {
                        Ok(())
                    }
                },
                apply: |p| {
                    p.packed = p.required;
                    Ok(())
                },
            },
            Command {
                key: "seal",
                label: "Seal parcel",
                available: |p| {
                    if p.sealed {
                        Err("Already sealed".into())
                    } else if p.remaining() > 0 {
                        Err(format!("{} still to pack", p.remaining()))
                    } else {
                        Ok(())
                    }
                },
                apply: |p| {
                    p.sealed = true;
                    Ok(())
                },
            },
        ],
        tabs: vec![
            Tab {
                key: "queue",
                label: "Queue",
                groups: vec![Group {
                    key: "orders",
                    label: "Outbound orders",
                    tasks: vec![Lookup {
                        fields: &["route", "status", "left"],
                        open: "pack",
                    }],
                }],
            },
            Tab {
                key: "pack",
                label: "Pack",
                groups: vec![
                    Group {
                        key: "order",
                        label: "Dispatch",
                        tasks: vec![Passage("item"), Passage("route"), Passage("status")],
                    },
                    Group {
                        key: "contents",
                        label: "Changing the count breaks the seal",
                        tasks: vec![
                            Inspect("required"),
                            Adjust("packed"),
                            Inspect("left"),
                            Invoke("fill"),
                            Invoke("seal"),
                            Compose("note"),
                        ],
                    },
                ],
            },
        ],
    }
}
