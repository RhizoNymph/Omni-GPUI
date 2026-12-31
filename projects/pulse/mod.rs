//! Three independent one-bar sessions. Timing and playback are provided by the host.
use omni::{
    Group, Quantity, Record, Scale, Spec, Tab,
    Task::*,
    media::{Pattern, Track, Voice},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Song {
    id: u64,
    name: String,
    bpm: i32,
    pattern: Pattern,
}
impl Record for Song {
    fn id(&self) -> u64 {
        self.id
    }
    fn label(&self) -> &str {
        &self.name
    }
}
pub fn seed() -> Vec<Song> {
    use Voice::*;
    [("Sketch", 108), ("Take 2", 128), ("Blank", 90)]
        .into_iter()
        .enumerate()
        .map(|(i, (name, bpm))| {
            let tracks = [
                ("Kick", Kick, 85),
                ("Snare", Snare, 60),
                ("Hi-hat", Hat, 45),
                ("Bass", Bass, 65),
            ]
            .into_iter()
            .enumerate()
            .map(|(n, (label, voice, level))| {
                let mut steps = [false; 16];
                // Short percussion exercises for auditioning the sequencer.
                let hits: &[usize] = match (i, n) {
                    (0, 0) => &[0, 6, 8, 11],
                    (0, 1) => &[4, 12],
                    (0, 2) => &[2, 6, 10, 14],
                    (1, 0) => &[0, 4, 8, 12],
                    (1, 1) => &[7, 12],
                    (1, 2) => &[0, 2, 4, 6, 8, 10, 12, 14],
                    _ => &[],
                };
                for &beat in hits {
                    steps[beat] = true
                }
                Track {
                    name: label.into(),
                    voice,
                    level,
                    steps,
                    mute: false,
                    solo: false,
                }
            })
            .collect();
            Song {
                id: i as u64 + 1,
                name: name.into(),
                bpm,
                pattern: Pattern { tracks },
            }
        })
        .collect()
}
pub fn spec() -> Spec<Song> {
    Spec {
        key: "pulse",
        title: "Pulse",
        version: 1,
        quantities: vec![Quantity {
            key: "bpm",
            label: "Tempo",
            scale: Scale {
                min: 60,
                max: 180,
                step: 1,
                unit: "BPM",
            },
            get: |s| s.bpm,
            set: Some(|s, v| s.bpm = v),
        }],
        commands: vec![],
        prose: vec![],
        tabs: vec![Tab {
            key: "song",
            label: "Session",
            groups: vec![
                Group {
                    key: "songs",
                    label: "Loops",
                    tasks: vec![Browse],
                },
                Group {
                    key: "clock",
                    label: "Timing",
                    tasks: vec![Adjust("bpm")],
                },
                Group {
                    key: "tracks",
                    label: "Tracks",
                    tasks: vec![Sequence {
                        key: "pattern",
                        tempo: "bpm",
                        get: |s| &s.pattern,
                        edit: |s| &mut s.pattern,
                    }],
                },
            ],
        }],
    }
}
