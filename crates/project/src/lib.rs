//! The project file: sounds (a family tree of steps) and where they play.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Project {
    pub version: u32,
    pub name: String,
    pub bpm: f32,
    pub bars: u32,
    pub sounds: Vec<Sound>,
    pub tracks: Vec<Track>,
}

/// A sound is its parent's steps followed by its own.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Sound {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Note used to audition the sound on its own.
    pub note: String,
    /// Audition length in beats.
    #[serde(default = "one")]
    pub beats: f32,
    pub steps: Vec<Step>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Step {
    /// What was asked, in plain words.
    pub say: String,
    #[serde(rename = "do")]
    pub ops: Vec<Op>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Wave {
    Sine,
    Saw,
    Square,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
#[serde(rename_all = "lowercase")]
pub enum FilterKind {
    Low,
    High,
    Band,
}

/// One change to a sound. Later settings of the same kind replace earlier ones.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    Wave {
        wave: Wave,
    },
    /// Copies of the tone, slightly out of tune and spread left to right.
    Copies {
        count: u32,
        cents: f32,
        width: f32,
    },
    /// Another tone an octave below.
    Sub {
        level: f32,
    },
    /// A second tone wobbling the first very fast. `feedback` makes it hiss.
    Fm {
        ratio: f32,
        amount: f32,
        feedback: f32,
        decay: f32,
    },
    /// Multiply by a second tone, for metallic sounds.
    Ring {
        ratio: f32,
        mix: f32,
    },
    /// Pitch moving over the note, in semitones from the note played.
    Pitch {
        from: f32,
        to: f32,
        time: f32,
    },
    /// Attack, decay, sustain level, release (seconds).
    Shape {
        attack: f32,
        decay: f32,
        sustain: f32,
        release: f32,
    },
    /// Retrigger quickly several times, as a clap does.
    Bursts {
        count: u32,
        gap: f32,
    },
    Drive {
        amount: f32,
    },
    /// Cutoff glides from `from` to `to` hertz over `time` seconds.
    Filter {
        kind: FilterKind,
        from: f32,
        to: f32,
        time: f32,
        resonance: f32,
    },
    /// Second filter, always on the whole note.
    LowCut {
        hz: f32,
    },
    /// Sixteenth-note rhythm: `x` is on, `.` is off.
    Chop {
        pattern: String,
        depth: f32,
        soft: f32,
    },
    /// Duck in time with the kick.
    Pump {
        depth: f32,
    },
    Echo {
        beats: f32,
        feedback: f32,
        mix: f32,
    },
    Room {
        size: f32,
        mix: f32,
    },
    /// Freeze the note to audio and play it backwards.
    Reverse,
    /// Freeze the note and play it faster or slower, tape style.
    Speed {
        semitones: f32,
    },
    /// Keep only part of the frozen note (fractions of its length).
    Slice {
        start: f32,
        end: f32,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Track {
    pub sound: String,
    pub level_db: f32,
    #[serde(default)]
    pub pan: f32,
    pub parts: Vec<Part>,
}

/// A pattern repeated from bar `from` through bar `to` (both included).
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Part {
    pub from: u32,
    pub to: u32,
    /// Bars in one pass of the pattern.
    #[serde(default = "one_bar")]
    pub every: u32,
    /// [start in sixteenths, length in sixteenths, note, strength 0..1]
    pub notes: Vec<(f32, f32, String, f32)>,
}

fn one() -> f32 {
    1.0
}
fn one_bar() -> u32 {
    1
}

/// "A4" is 69. Sharps as "C#3".
pub fn note_number(name: &str) -> Result<f32, String> {
    let bad = || format!("'{name}' is not a note; write it like A4 or C#3");
    let mut chars = name.chars();
    let base: i32 = match chars.next().ok_or_else(bad)? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return Err(bad()),
    };
    let rest = chars.as_str();
    let (sharp, octave) = match rest.strip_prefix('#') {
        Some(r) => (1, r),
        None => (0, rest),
    };
    let octave: i32 = octave.parse().map_err(|_| bad())?;
    Ok(((octave + 1) * 12 + base + sharp) as f32)
}

impl Project {
    pub fn from_json(text: &str) -> Result<Self, String> {
        let project: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        project.check()?;
        Ok(project)
    }

    pub fn sound(&self, name: &str) -> Result<&Sound, String> {
        self.sounds
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| format!("there is no sound called '{name}'"))
    }

    /// A sound and its ancestors, oldest first.
    pub fn lineage(&self, name: &str) -> Result<Vec<&Sound>, String> {
        let mut chain = vec![self.sound(name)?];
        let mut seen = HashSet::from([name]);
        while let Some(parent) = chain[chain.len() - 1].from.as_deref() {
            if !seen.insert(parent) {
                return Err(format!("'{name}' descends from itself"));
            }
            chain.push(self.sound(parent)?);
        }
        chain.reverse();
        Ok(chain)
    }

    fn check(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!("unsupported project version {}", self.version));
        }
        if !(40.0..=300.0).contains(&self.bpm) {
            return Err("tempo must be between 40 and 300".into());
        }
        for s in &self.sounds {
            self.lineage(&s.name)?;
            note_number(&s.note)?;
        }
        for t in &self.tracks {
            self.sound(&t.sound)?;
            for p in &t.parts {
                if p.from < 1 || p.to < p.from || p.every < 1 {
                    return Err(format!("bad bar range on track '{}'", t.sound));
                }
                for n in &p.notes {
                    note_number(&n.2)?;
                }
            }
        }
        Ok(())
    }
}
