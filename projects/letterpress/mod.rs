//! A miniature exhibition. The label proof is invalidated by any copy change.
use omni::{Command, Group, Prose, Quantity, Record, Scale, Spec, Tab, Task::*};
use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    id: u64,
    name: String,
    source: String,
    caption: String,
    credit: String,
    approved: bool,
}
impl Record for Label {
    fn id(&self) -> u64 {
        self.id
    }
    fn label(&self) -> &str {
        &self.name
    }
    fn validate(&self) -> omni::Result<()> {
        if self.approved {
            self.can_print()?
        }
        Ok(())
    }
}
fn count(s: &str) -> i32 {
    i32::try_from(s.graphemes(true).count()).unwrap_or(i32::MAX)
}
impl Label {
    fn room(&self) -> i32 {
        96 - count(&self.caption)
    }
    fn can_print(&self) -> omni::Result<()> {
        if self.caption.trim().is_empty() {
            return Err("Write a caption first".into());
        }
        if self.room() < 0 {
            return Err(format!("Cut {} characters", -self.room()));
        }
        if self.credit.trim().is_empty() {
            return Err("Add a credit".into());
        }
        Ok(())
    }
    fn state(&self) -> &str {
        if self.approved {
            "Approved"
        } else if self.can_print().is_ok() {
            "In review"
        } else {
            "Draft"
        }
    }
}
pub fn seed() -> Vec<Label> {
    [
        ("Café","The café closed at midnight. Its brass key lived under a blue saucer.\n\nA tram driver found it in the pocket of a borrowed coat forty years later. Credit the night porter, Ana Ruiz.",
        "For forty years the key to the Café de la Lune travelled across town in the pocket of a borrowed winter coat.","Ana Ruiz"),
        ("Ferry","A punched ticket from the last crossing between the two piers. The passenger wrote the tide on the back. Credit the Elm Island archive.",
        "Last ferry, low tide.\nOne passenger and a bicycle.",""),
        ("Type","Read the first line in the mirror. The printer set it on a Sunday, using a spare accent above the final e. Credit Noël Hart.",
        "One spare accent turned a cafe\u{301} into a landmark.","Noël Hart"),
        ("Mail","An envelope made from the endpaper of an atlas. The postmark covers half a continent. Credit the Vale collection.",
        "","Vale collection"),
        ("Bell","A cast bell stood on the counter for three generations. Visitors were asked to ring twice. Credit the Kováč family.",
        "Ring twice. The first chime woke the dog. The second brought the shopkeeper.","Kováč family"),
    ].into_iter().enumerate().map(|(i,(name,source,caption,credit))|Label{id:i as u64+1,name:name.into(),source:source.into(),caption:caption.into(),credit:credit.into(),approved:false}).collect()
}
pub fn spec() -> Spec<Label> {
    Spec {
        key: "letterpress",
        title: "Letterpress",
        version: 1,
        quantities: vec![Quantity {
            key: "room",
            label: "Space left",
            scale: Scale {
                min: i32::MIN,
                max: 96,
                step: 1,
                unit: "chars",
            },
            get: Label::room,
            set: None,
        }],
        prose: vec![
            Prose {
                key: "source",
                label: "Curator notes",
                get: |l| &l.source,
                set: None,
            },
            Prose {
                key: "copy",
                label: "Caption",
                get: |l| &l.caption,
                set: Some(|l, s| {
                    l.caption = s;
                    l.approved = false
                }),
            },
            Prose {
                key: "credit",
                label: "Credit",
                get: |l| &l.credit,
                set: Some(|l, s| {
                    l.credit = s;
                    l.approved = false
                }),
            },
            Prose {
                key: "state",
                label: "Status",
                get: Label::state,
                set: None,
            },
        ],
        commands: vec![
            Command {
                key: "approve",
                label: "Approve label",
                available: |l| {
                    if l.approved {
                        Err("Already approved".into())
                    } else {
                        l.can_print()
                    }
                },
                apply: |l| {
                    l.approved = true;
                    Ok(())
                },
            },
            Command {
                key: "clear",
                label: "Retract approval",
                available: |l| {
                    if l.approved {
                        Ok(())
                    } else {
                        Err("Not approved".into())
                    }
                },
                apply: |l| {
                    l.approved = false;
                    Ok(())
                },
            },
        ],
        tabs: vec![
            Tab {
                key: "edit",
                label: "Edit",
                groups: vec![
                    Group {
                        key: "objects",
                        label: "Objects",
                        tasks: vec![Browse],
                    },
                    Group {
                        key: "story",
                        label: "Archive",
                        tasks: vec![Passage("source")],
                    },
                    Group {
                        key: "proof",
                        label: "Wall label · 96 characters",
                        tasks: vec![
                            Compose("copy"),
                            Inspect("room"),
                            Compose("credit"),
                            Invoke("approve"),
                        ],
                    },
                ],
            },
            Tab {
                key: "proofs",
                label: "Proofs",
                groups: vec![
                    Group {
                        key: "index",
                        label: "Print queue",
                        tasks: vec![Lookup {
                            fields: &["state", "credit", "room"],
                            open: "edit",
                        }],
                    },
                    Group {
                        key: "print",
                        label: "Selected proof",
                        tasks: vec![Passage("copy"), Passage("credit"), Invoke("clear")],
                    },
                ],
            },
        ],
    }
}
