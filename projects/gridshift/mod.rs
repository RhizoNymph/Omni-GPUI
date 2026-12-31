//! A one-day sandbox. Negative values mean the site exports power.
use omni::{Command, Group, Quantity, Record, Scale, Spec, Tab, Task::*};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    id: u64,
    name: String,
    base: i32,
    sun: i32,
    shift: i32,
    battery: i32,
    locked: bool,
}
impl Record for Site {
    fn id(&self) -> u64 {
        self.id
    }
    fn label(&self) -> &str {
        &self.name
    }
    fn validate(&self) -> omni::Result<()> {
        if !(0..=60).contains(&self.base) || !(0..=160).contains(&self.sun) {
            return Err("Invalid site profile".into());
        }
        if self.locked && self.peak() > LIMIT {
            return Err("Peak exceeds the import limit".into());
        }
        Ok(())
    }
}
const LIMIT: i32 = 60;
impl Site {
    // A four-hour batch starts at 17:00 plus an offset. The battery moves
    // four hours of consumption from the evening to the middle of the day.
    fn curve(&self) -> Vec<i32> {
        (0i32..24)
            .map(|hour| {
                let pv = self.sun * (36 - (hour - 12).pow(2)).max(0) / 36;
                let batch = if (17 + self.shift..21 + self.shift).contains(&hour) {
                    45
                } else {
                    0
                };
                let battery = match hour {
                    10..=13 => self.battery,
                    17..=20 => -self.battery,
                    _ => 0,
                };
                self.base + if (7..21).contains(&hour) { 15 } else { 0 } + batch + battery - pv
            })
            .collect()
    }
    fn peak(&self) -> i32 {
        self.curve().into_iter().max().unwrap()
    }
    fn margin(&self) -> i32 {
        LIMIT - self.peak()
    }
}
pub fn seed() -> Vec<Site> {
    [
        ("Quarry", 32, 100),
        ("Annex", 12, 60),
        ("Mill", 40, 140),
        ("Docks", 25, 85),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (name, base, sun))| Site {
        id: i as u64 + 1,
        name: name.into(),
        base,
        sun,
        shift: 0,
        battery: 0,
        locked: false,
    })
    .collect()
}
fn kw(min: i32, max: i32, step: u32) -> Scale {
    Scale {
        min,
        max,
        step,
        unit: "kW",
    }
}
pub fn spec() -> Spec<Site> {
    Spec {
        key: "gridshift",
        title: "Gridshift",
        version: 1,
        quantities: vec![
            Quantity {
                key: "shift",
                label: "Start offset",
                scale: Scale {
                    min: -10,
                    max: 3,
                    step: 1,
                    unit: "h",
                },
                get: |s| s.shift,
                set: Some(|s, v| {
                    s.shift = v;
                    s.locked = false
                }),
            },
            Quantity {
                key: "battery",
                label: "Battery",
                scale: kw(0, 50, 5),
                get: |s| s.battery,
                set: Some(|s, v| {
                    s.battery = v;
                    s.locked = false
                }),
            },
            Quantity {
                key: "peak",
                label: "Peak import",
                scale: kw(0, 180, 1),
                get: Site::peak,
                set: None,
            },
            Quantity {
                key: "margin",
                label: "Headroom",
                scale: kw(-120, 60, 1),
                get: Site::margin,
                set: None,
            },
        ],
        prose: vec![],
        commands: vec![
            Command {
                key: "save",
                label: "Accept plan",
                available: |s| {
                    if s.locked {
                        Err("Plan accepted".into())
                    } else if s.margin() < 0 {
                        Err(format!("Cut the peak by {} kW", -s.margin()))
                    } else {
                        Ok(())
                    }
                },
                apply: |s| {
                    s.locked = true;
                    Ok(())
                },
            },
            Command {
                key: "reset",
                label: "Restore baseline",
                available: |s| {
                    if s.shift == 0 && s.battery == 0 && !s.locked {
                        Err("At baseline".into())
                    } else {
                        Ok(())
                    }
                },
                apply: |s| {
                    s.shift = 0;
                    s.battery = 0;
                    s.locked = false;
                    Ok(())
                },
            },
        ],
        tabs: vec![
            Tab {
                key: "plan",
                label: "Plan",
                groups: vec![
                    Group {
                        key: "sites",
                        label: "Sites",
                        tasks: vec![Browse],
                    },
                    Group {
                        key: "load",
                        label: "Import limit · 60 kW",
                        tasks: vec![
                            Trend {
                                label: "00–23 h · negative is export",
                                unit: "kW",
                                samples: Site::curve,
                            },
                            Inspect("peak"),
                            Inspect("margin"),
                        ],
                    },
                    Group {
                        key: "dispatch",
                        label: "Move a 4 h batch from 17:00",
                        tasks: vec![
                            Adjust("shift"),
                            Adjust("battery"),
                            Invoke("save"),
                            Invoke("reset"),
                        ],
                    },
                ],
            },
            Tab {
                key: "sites",
                label: "Fleet",
                groups: vec![
                    Group {
                        key: "margin",
                        label: "Headroom · below zero exceeds the limit",
                        tasks: vec![Compare {
                            field: "margin",
                            open: "plan",
                        }],
                    },
                    Group {
                        key: "peaks",
                        label: "Peak import",
                        tasks: vec![Compare {
                            field: "peak",
                            open: "plan",
                        }],
                    },
                ],
            },
        ],
    }
}
