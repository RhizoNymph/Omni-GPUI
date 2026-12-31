//! Timelines and bounded musical patterns are data. Playback never edits the document.
use crate::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Speaker {
    Person,
    Assistant,
    Tool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub speaker: Speaker,
    pub author: String,
    pub body: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Voice {
    Kick,
    Snare,
    Hat,
    Bass,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub name: String,
    pub voice: Voice,
    pub steps: [bool; 16],
    pub level: u8,
    pub mute: bool,
    pub solo: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pattern {
    pub tracks: Vec<Track>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    Hit(usize, usize),
    Mute(usize),
    Solo(usize),
    Level(usize, i8),
    Clear,
}
impl Pattern {
    pub fn validate(&self) -> Result<()> {
        if self.tracks.is_empty()
            || self.tracks.len() > 16
            || self
                .tracks
                .iter()
                .any(|t| t.level > 100 || t.name.trim().is_empty())
        {
            return Err("Expected 1–16 named tracks with levels from 0 to 100".into());
        }
        Ok(())
    }
    pub fn change(&mut self, action: Change) -> Result<()> {
        use Change::*;
        let index = match action {
            Clear => {
                for track in &mut self.tracks {
                    track.steps.fill(false)
                }
                return Ok(());
            }
            Hit(i, _) | Mute(i) | Solo(i) | Level(i, _) => i,
        };
        let track = self.tracks.get_mut(index).ok_or("Unknown track")?;
        match action {
            Hit(_, step) => {
                let v = track.steps.get_mut(step).ok_or("Step outside the bar")?;
                *v = !*v
            }
            Mute(_) => track.mute = !track.mute,
            Solo(_) => track.solo = !track.solo,
            Level(_, by) => track.level = track.level.saturating_add_signed(by).min(100),
            Clear => unreachable!(),
        }
        Ok(())
    }
}
