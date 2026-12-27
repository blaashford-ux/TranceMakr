//! Starting points: pattern ideas, style layouts, and remembered taste.

use super::track::{GetPattern, SectionSpec, SetArrangement, WritePattern};
use super::{Outcome, Session};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Idea {
    Bass,
    Chords,
    Arpeggio,
    Melody,
}

#[derive(Deserialize, JsonSchema, Clone, Copy, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Uplifting,
    Progressive,
    Psy,
    Tech,
}

impl Style {
    pub fn tempo(self) -> f32 {
        match self {
            Style::Uplifting => 138.0,
            Style::Progressive => 128.0,
            Style::Psy => 142.0,
            Style::Tech => 136.0,
        }
    }

    /// Name, bars and energy of each section.
    fn layout(self) -> [(&'static str, u32, u8); 6] {
        let [intro, groove, breakdown, build, drop, outro] = match self {
            Style::Uplifting => [(16, 3), (16, 5), (16, 3), (8, 7), (32, 10), (16, 3)],
            Style::Progressive => [(32, 3), (32, 5), (16, 3), (16, 6), (32, 8), (32, 3)],
            Style::Psy => [(16, 4), (32, 7), (8, 3), (8, 7), (32, 10), (16, 4)],
            Style::Tech => [(16, 4), (32, 6), (8, 4), (8, 7), (32, 9), (16, 4)],
        };
        [
            ("Intro", intro.0, intro.1),
            ("Groove", groove.0, groove.1),
            ("Breakdown", breakdown.0, breakdown.1),
            ("Build", build.0, build.1),
            ("Drop", drop.0, drop.1),
            ("Outro", outro.0, outro.1),
        ]
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct SuggestPattern {
    pub sound: String,
    pub section: String,
    pub kind: Idea,
    /// Such as "A minor" or "F# minor". Defaults to the project's.
    pub key: Option<String>,
    /// Which chord sequence, 1 to 4. Use the same one for every part so they
    /// agree. Default 1.
    pub progression: Option<u32>,
    /// Another number gives another idea of the same kind. Default 1.
    pub idea: Option<u32>,
    /// Flavours the bassline. Default uplifting.
    pub style: Option<Style>,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct LayOut {
    pub style: Style,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct Remember {
    /// Something about their taste, in plain words, such as "likes dry basses".
    pub note: String,
    /// Remove it instead.
    #[serde(default)]
    pub forget: bool,
}

/// What has been learnt about the person, across all their projects.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Taste {
    pub notes: Vec<String>,
    /// How often each word has been used.
    pub words: BTreeMap<String, u32>,
}

/// Root (0 = C) and whether it is major.
fn key_of(text: &str) -> Result<(i32, bool), String> {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let mut parts = text.split_whitespace();
    let root = parts.next().unwrap_or("");
    let root = NAMES.iter().position(|&n| n == root);
    match (root, parts.next(), parts.next()) {
        (Some(r), Some("minor"), None) => Ok((r as i32, false)),
        (Some(r), Some("major"), None) => Ok((r as i32, true)),
        _ => Err(format!(
            "'{text}' is not a key; write it like 'A minor' or 'F# major'"
        )),
    }
}

fn name(midi: i32) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", NAMES[(midi % 12) as usize], midi / 12 - 1)
}

/// The `degree`th note of the scale above the key note, climbing octaves.
fn step_of(major: bool, degree: i32) -> i32 {
    let scale = if major {
        [0, 2, 4, 5, 7, 9, 11]
    } else {
        [0, 2, 3, 5, 7, 8, 10]
    };
    degree.div_euclid(7) * 12 + scale[degree.rem_euclid(7) as usize]
}

/// Repeatable chance.
struct Dice(u32);

impl Dice {
    fn roll(&mut self, sides: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) % sides
    }
}

type Notes = Vec<(f32, f32, String, f32)>;

/// Four bars, one chord each.
fn ideas(kind: Idea, key: (i32, bool), progression: u32, idea: u32, style: Style) -> Notes {
    let (root, major) = key;
    // Scale degrees (0 = the key note) of each bar's chord.
    let chords: [i32; 4] = match (major, progression) {
        (false, 2) => [0, 3, 5, 4],
        (false, 3) => [5, 6, 0, 0],
        (false, 4) => [0, 6, 5, 6],
        (false, _) => [0, 5, 2, 6],
        (true, 2) => [0, 5, 3, 4],
        (true, 3) => [3, 4, 0, 0],
        (true, 4) => [5, 3, 0, 4],
        (true, _) => [0, 4, 5, 3],
    };
    let mut dice = Dice(0x9E37_79B9 ^ idea.wrapping_mul(0x0100_0193).wrapping_add(kind as u32));
    let mut notes = Notes::new();
    for (bar, &chord) in chords.iter().enumerate() {
        let start = (bar * 16) as f32;
        // Keep chords above the key note low in the octave from climbing high.
        let chord = if chord > 3 { chord - 7 } else { chord };
        let at = |degree: i32, octave: i32| name((octave + 1) * 12 + root + step_of(major, degree));
        match kind {
            Idea::Chords => {
                let spread = [[0, 2, 4], [2, 4, 7], [4, 7, 9]][(idea.max(1) - 1) as usize % 3];
                for tone in spread {
                    notes.push((start, 16.0, at(chord + tone, 3), 0.8));
                }
            }
            Idea::Bass => {
                // Psy rolls between the kicks; the others leave more air.
                let patterns: &[&[u32]] = match style {
                    Style::Psy => &[
                        &[1, 2, 3, 5, 6, 7, 9, 10, 11, 13, 14, 15],
                        &[2, 3, 6, 7, 10, 11, 14, 15],
                    ],
                    Style::Progressive => {
                        &[&[2, 6, 10, 14], &[2, 6, 7, 10, 14, 15], &[3, 6, 11, 14]]
                    }
                    _ => &[
                        &[2, 6, 10, 14],
                        &[2, 3, 6, 7, 10, 11, 14, 15],
                        &[1, 2, 3, 5, 6, 7, 9, 10, 11, 13, 14, 15],
                        &[2, 5, 6, 10, 13, 14],
                    ],
                };
                for &s in patterns[(idea.max(1) - 1) as usize % patterns.len()] {
                    let accent = if s % 4 == 2 { 1.0 } else { 0.7 };
                    notes.push((start + s as f32, 1.0, at(chord, 1), accent));
                }
            }
            Idea::Arpeggio => {
                let shapes: [[i32; 4]; 4] =
                    [[0, 2, 4, 7], [7, 4, 2, 4], [0, 4, 7, 9], [0, 7, 4, 2]];
                let shape = shapes[(idea.max(1) - 1) as usize % 4];
                for s in 0..16 {
                    let accent = if s % 4 == 0 { 1.0 } else { 0.65 };
                    notes.push((start + s as f32, 1.0, at(chord + shape[s % 4], 4), accent));
                }
            }
            Idea::Melody => {
                let rhythms: [&[(u32, u32)]; 4] = [
                    &[(0, 3), (3, 3), (6, 2), (8, 4), (12, 4)],
                    &[(0, 6), (6, 6), (12, 4)],
                    &[(0, 2), (2, 2), (4, 4), (10, 2), (12, 4)],
                    &[(0, 4), (4, 2), (7, 3), (10, 6)],
                ];
                let rhythm = rhythms[dice.roll(4) as usize];
                // Start on a note of the chord, then mostly walk by steps.
                let mut degree = chord + [0, 2, 4, 7][dice.roll(4) as usize];
                for (i, &(s, length)) in rhythm.iter().enumerate() {
                    if i > 0 {
                        degree += [-2, -1, -1, 1, 1, 2][dice.roll(6) as usize];
                        degree = degree.clamp(chord - 2, chord + 9);
                    }
                    let strength = if i == 0 { 1.0 } else { 0.8 };
                    notes.push((start + s as f32, length as f32, at(degree, 4), strength));
                }
            }
        }
    }
    notes
}

impl Session {
    pub(super) fn taste(&self) -> Taste {
        fs::read_to_string(self.dir.join("taste.habits"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save_taste(&self, taste: &Taste) -> Result<(), String> {
        let text = serde_json::to_string_pretty(taste).map_err(|e| e.to_string())?;
        self.write(self.dir.join("taste.habits"), text)
    }

    /// Count the words a change used. Losing a count is not worth an error.
    pub(super) fn count_words<'a>(&self, words: impl Iterator<Item = &'a str>) {
        let mut taste = self.taste();
        for word in words {
            *taste.words.entry(word.to_string()).or_default() += 1;
        }
        let _ = self.save_taste(&taste);
    }

    /// Notes, and the words used most, for whoever is helping.
    pub(super) fn taste_summary(&self) -> serde_json::Value {
        let taste = self.taste();
        let mut words: Vec<_> = taste.words.into_iter().collect();
        words.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        words.truncate(6);
        serde_json::json!({
            "notes": taste.notes,
            "words_they_use_most": words.iter().map(|w| &w.0).collect::<Vec<_>>(),
        })
    }

    pub fn remember(&mut self, a: Remember) -> Outcome {
        let note = a.note.trim().to_string();
        if note.is_empty() || note.len() > 200 {
            return Err("a note is 1 to 200 letters".into());
        }
        let mut taste = self.taste();
        taste.notes.retain(|n| n != &note);
        if !a.forget {
            taste.notes.push(note.clone());
            let extra = taste.notes.len().saturating_sub(30);
            taste.notes.drain(..extra);
        }
        self.save_taste(&taste)?;
        let did = if a.forget { "Forgot" } else { "Remembered" };
        Ok(format!("{did}: {note}").into())
    }

    pub fn suggest_pattern(&mut self, a: SuggestPattern) -> Outcome {
        self.check_revision(a.revision)?;
        let key = a.key.unwrap_or_else(|| self.project.key.clone());
        let parsed = key_of(&key)?;
        let progression = a.progression.unwrap_or(1).clamp(1, 4);
        let idea = a.idea.unwrap_or(1).max(1);
        let notes = ideas(
            a.kind,
            parsed,
            progression,
            idea,
            a.style.unwrap_or_default(),
        );
        let kind = format!("{:?}", a.kind).to_lowercase();
        // The key travels with the project, so later ideas agree.
        let before = self.project.key.clone();
        self.project.key = key.clone();
        let written = self.write_pattern(WritePattern {
            sound: a.sound.clone(),
            section: a.section.clone(),
            steps: None,
            note: None,
            notes: Some(notes),
            every: Some(4),
            from_bar: None,
            to_bar: None,
            revision: a.revision,
        });
        if written.is_err() {
            self.project.key = before;
        }
        let reply = written?;
        let mut text = format!(
            "{kind} idea {idea} in {key}, chord sequence {progression}. {}",
            reply.text
        );
        if let Ok(pattern) = self.get_pattern(GetPattern {
            sound: a.sound,
            section: a.section,
        }) {
            text += &format!(" Notes: {}", pattern.text);
        }
        Ok(text.into())
    }

    pub fn lay_out(&mut self, a: LayOut) -> Outcome {
        self.check_revision(a.revision)?;
        let sections = a
            .style
            .layout()
            .into_iter()
            .map(|(name, bars, energy)| SectionSpec {
                name: name.into(),
                bars,
                energy: Some(energy),
                was: None,
            })
            .collect();
        self.set_arrangement(SetArrangement {
            sections,
            tempo: Some(a.style.tempo()),
            revision: a.revision,
        })
    }
}
