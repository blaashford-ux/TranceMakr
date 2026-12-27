//! The project file: sounds (a family tree of steps) and where they play.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Project {
    pub version: u32,
    pub name: String,
    pub bpm: f32,
    /// The key that pattern ideas are written in.
    #[serde(default = "a_minor")]
    pub key: String,
    /// Length when there are no sections.
    pub bars: u32,
    /// The arrangement, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<Section>,
    pub sounds: Vec<Sound>,
    /// Settings for the finished mix.
    #[serde(default)]
    pub master: Master,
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
    /// Blocks switched off, to hear what they were doing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<Block>,
}

/// A stage of the chain a sound passes through.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Block {
    /// The tone itself: wave, copies, sub, fm, ring, pitch.
    Start,
    /// How a note starts and fades: shape, bursts.
    Shape,
    /// Rhythm: chop and pump.
    Chop,
    /// Drive and filters.
    Colour,
    /// Echo and room.
    Space,
    /// Edits to the frozen audio: reverse, speed, slice.
    Captured,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Step {
    /// What was asked, in plain words.
    pub say: String,
    #[serde(rename = "do")]
    pub ops: Vec<Op>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Wave {
    Sine,
    Saw,
    Square,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FilterKind {
    Low,
    High,
    Band,
}

/// One change to a sound. Later settings of the same kind replace earlier ones.
#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// A wave that changes shape as it plays. Positions run 0 sine, 1 hollow,
    /// 2 buzzy, 3 thin and nasal. Glides from `from` to `to` over `time`
    /// seconds. Both 0 turns it off.
    Morph {
        from: f32,
        to: f32,
        time: f32,
    },
    /// Hard sync: a second wave restarted by the first, its speed swept from
    /// `from` to `to` times the note. Both 1 turns it off. Tearing, vocal leads.
    Sync {
        from: f32,
        to: f32,
        time: f32,
    },
    /// A plucked string, worked out from physics, blended in by `mix`. It rings
    /// for about `decay` seconds; `brightness` 0-1.
    #[serde(rename = "string")]
    Strings {
        mix: f32,
        decay: f32,
        brightness: f32,
    },
    /// Makes the tone say a vowel, gliding from one to another.
    Vowel {
        from: Vowel,
        to: Vowel,
        time: f32,
        mix: f32,
    },
    /// Gives this sound the changing shape of another, `with`: a vocoder.
    /// An empty name or mix 0 turns it off.
    Vocode {
        with: String,
        mix: f32,
    },
    /// A glittering tail an octave up.
    Shimmer {
        size: f32,
        mix: f32,
    },
    /// Repeats the first `size` seconds `count` times, each shorter by
    /// `rush` (0-1). A count of 1 turns it off.
    Stutter {
        size: f32,
        count: u32,
        rush: f32,
    },
    /// The last `time` seconds slow to a stop, like a record. 0 turns it off.
    TapeStop {
        time: f32,
    },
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
    /// Freeze the note to audio and play it backwards. Applying it twice restores it.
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

/// A stretch of the track, such as an intro or a drop.
#[derive(Serialize, Deserialize, Clone, Debug, JsonSchema)]
pub struct Section {
    pub name: String,
    pub bars: u32,
    /// 1 (calm) to 10 (everything). For the picture of the track's shape.
    #[serde(default = "middling")]
    pub energy: u8,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Track {
    pub sound: String,
    pub level_db: f32,
    #[serde(default)]
    pub pan: f32,
    #[serde(flatten)]
    pub strip: Strip,
    pub parts: Vec<Part>,
    /// Changes over time.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ramps: Vec<Ramp>,
}

/// The rest of a sound's mixer strip.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Strip {
    /// Tone, in decibels, -15 to 15.
    pub low_db: f32,
    pub mid_db: f32,
    pub high_db: f32,
    /// 0 to 1: evens out and thickens the hits.
    pub punch: f32,
    /// 0 to 1: how much goes to the shared room.
    pub reverb: f32,
    /// 0 to 1: how much goes to the shared echo.
    pub echo: f32,
    pub mute: bool,
    /// Which group fader it follows, if not the one its name suggests.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<Group>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Drums,
    Bass,
    Music,
    Effects,
}

impl Group {
    /// The group a sound's name suggests.
    pub fn of(sound: &str) -> Self {
        let name = sound.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
        if has(&["riser", "fall", "impact", "reverse", "suck", "sweep"]) {
            Group::Effects
        } else if has(&[
            "kick", "clap", "snare", "hat", "cymbal", "roll", "crash", "perc",
        ]) {
            Group::Drums
        } else if has(&["bass"]) {
            Group::Bass
        } else {
            Group::Music
        }
    }
}

/// Group faders and the final stage, all in decibels except `glue`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Master {
    pub drums_db: f32,
    pub bass_db: f32,
    pub music_db: f32,
    pub effects_db: f32,
    pub low_db: f32,
    pub mid_db: f32,
    pub high_db: f32,
    /// 0 to 1: gentle compression that holds the mix together.
    pub glue: f32,
}

impl Master {
    pub fn group_db(&self, group: Group) -> f32 {
        match group {
            Group::Drums => self.drums_db,
            Group::Bass => self.bass_db,
            Group::Music => self.music_db,
            Group::Effects => self.effects_db,
        }
    }
}

/// A pattern repeated through a section, or through bars of the whole track.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Part {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// First and last bar (both included), counted within the section.
    /// Zero for `to` means the end of the section.
    #[serde(default = "one_bar")]
    pub from: u32,
    #[serde(default)]
    pub to: u32,
    /// Bars in one pass of the pattern.
    #[serde(default = "one_bar")]
    pub every: u32,
    /// [start in sixteenths, length in sixteenths, note, strength 0..1]
    pub notes: Vec<(f32, f32, String, f32)>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Vowel {
    A,
    E,
    I,
    O,
    U,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Automate {
    /// Volume, in decibels relative to the track's level.
    Level,
    /// Only what is below this many hertz gets through: opening it brightens.
    Lowpass,
    /// Only what is above this many hertz gets through: raising it thins.
    Highpass,
}

/// A steady change from the start to the end of a section.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Ramp {
    pub section: String,
    pub what: Automate,
    pub from: f32,
    pub to: f32,
}

impl Project {
    /// Older files have bar ranges and no sections: give them one.
    fn add_missing_section(&mut self) {
        if !self.sections.is_empty() || !(1..=128).contains(&self.bars) {
            return;
        }
        self.sections.push(Section {
            name: "Loop".into(),
            bars: self.bars,
            energy: 5,
        });
        for part in self.tracks.iter_mut().flat_map(|t| &mut t.parts) {
            part.section.get_or_insert_with(|| "Loop".into());
        }
    }
}

impl Ramp {
    pub fn check(&self) -> Result<(), String> {
        let (lo, hi) = match self.what {
            Automate::Level => (-60.0, 12.0),
            Automate::Lowpass | Automate::Highpass => (20.0, 20_000.0),
        };
        for v in [self.from, self.to] {
            if !(v.is_finite() && (lo..=hi).contains(&v)) {
                return Err(format!("{:?} goes from {lo} to {hi}, not {v}", self.what));
            }
        }
        Ok(())
    }
}

pub const MAX_BARS: u32 = 512;

impl Project {
    pub fn total_bars(&self) -> u32 {
        if self.sections.is_empty() {
            self.bars
        } else {
            self.sections
                .iter()
                .fold(0, |n, s| n.saturating_add(s.bars))
        }
    }

    /// First bar (counting from 1) and length of a section.
    pub fn span(&self, section: &str) -> Option<(u32, u32)> {
        let mut first = 1;
        for s in &self.sections {
            if s.name == section {
                return Some((first, s.bars));
            }
            first += s.bars;
        }
        None
    }

    /// The bars of the whole track that a part covers.
    pub fn part_bars(&self, part: &Part) -> Option<(u32, u32)> {
        let (start, length) = match &part.section {
            Some(name) => self.span(name)?,
            None => (1, self.total_bars()),
        };
        let to = if part.to == 0 {
            length
        } else {
            part.to.min(length)
        };
        (part.from >= 1 && part.from <= to).then(|| (start + part.from - 1, start + to - 1))
    }
}

impl Op {
    /// Refuse values that would be unsafe or absurd, saying which.
    pub fn check(&self) -> Result<(), String> {
        let within = |what: &str, v: f32, lo: f32, hi: f32| {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("{what} must be between {lo} and {hi}, not {v}"))
            }
        };
        match *self {
            Op::Wave { .. } | Op::Reverse => Ok(()),
            Op::Copies {
                count,
                cents,
                width,
            } => {
                within("count", count as f32, 1.0, 16.0)?;
                within("cents", cents, 0.0, 100.0)?;
                within("width", width, 0.0, 1.0)
            }
            Op::Sub { level } => within("level", level, 0.0, 2.0),
            Op::Fm {
                ratio,
                amount,
                feedback,
                decay,
            } => {
                within("ratio", ratio, 0.01, 32.0)?;
                within("amount", amount, 0.0, 40.0)?;
                within("feedback", feedback, 0.0, 6.0)?;
                within("decay", decay, 0.0, 30.0)
            }
            Op::Ring { ratio, mix } => {
                within("ratio", ratio, 0.01, 32.0)?;
                within("mix", mix, 0.0, 1.0)
            }
            Op::Pitch { from, to, time } => {
                within("from", from, -60.0, 60.0)?;
                within("to", to, -60.0, 60.0)?;
                within("time", time, 0.0, 60.0)
            }
            Op::Shape {
                attack,
                decay,
                sustain,
                release,
            } => {
                within("attack", attack, 0.0, 30.0)?;
                within("decay", decay, 0.0, 30.0)?;
                within("sustain", sustain, 0.0, 1.0)?;
                within("release", release, 0.0, 30.0)
            }
            Op::Bursts { count, gap } => {
                within("count", count as f32, 1.0, 16.0)?;
                within("gap", gap, 0.0, 0.5)
            }
            Op::Drive { amount } => within("amount", amount, 0.0, 4.0),
            Op::Filter {
                from,
                to,
                time,
                resonance,
                ..
            } => {
                within("from", from, 20.0, 20_000.0)?;
                within("to", to, 20.0, 20_000.0)?;
                within("time", time, 0.0, 60.0)?;
                within("resonance", resonance, 0.0, 1.0)
            }
            Op::LowCut { hz } => within("hz", hz, 0.0, 16_000.0),
            Op::Chop {
                ref pattern,
                depth,
                soft,
            } => {
                if pattern.len() > 128 || !pattern.chars().all(|c| "x. ".contains(c)) {
                    return Err("pattern is up to 64 steps of 'x' (on) and '.' (off)".into());
                }
                within("depth", depth, 0.0, 1.0)?;
                within("soft", soft, 0.0, 100.0)
            }
            Op::Pump { depth } => within("depth", depth, 0.0, 1.0),
            Op::Echo {
                beats,
                feedback,
                mix,
            } => {
                within("beats", beats, 0.0625, 8.0)?;
                within("feedback", feedback, 0.0, 0.9)?;
                within("mix", mix, 0.0, 1.0)
            }
            Op::Room { size, mix } => {
                within("size", size, 0.0, 1.0)?;
                within("mix", mix, 0.0, 1.0)
            }
            Op::Speed { semitones } => within("semitones", semitones, -36.0, 36.0),
            Op::Morph { from, to, time } => {
                within("from", from, 0.0, 3.0)?;
                within("to", to, 0.0, 3.0)?;
                within("time", time, 0.0, 60.0)
            }
            Op::Sync { from, to, time } => {
                within("from", from, 1.0, 16.0)?;
                within("to", to, 1.0, 16.0)?;
                within("time", time, 0.0, 60.0)
            }
            Op::Strings {
                mix,
                decay,
                brightness,
            } => {
                within("mix", mix, 0.0, 1.0)?;
                within("decay", decay, 0.05, 30.0)?;
                within("brightness", brightness, 0.0, 1.0)
            }
            Op::Vowel { time, mix, .. } => {
                within("time", time, 0.0, 60.0)?;
                within("mix", mix, 0.0, 1.0)
            }
            Op::Vocode { ref with, mix } => {
                if with.len() > 40 {
                    return Err("that is not a sound's name".into());
                }
                within("mix", mix, 0.0, 1.0)
            }
            Op::Shimmer { size, mix } => {
                within("size", size, 0.0, 1.0)?;
                within("mix", mix, 0.0, 1.0)
            }
            Op::Stutter { size, count, rush } => {
                within("size", size, 0.01, 2.0)?;
                within("count", count as f32, 1.0, 32.0)?;
                within("rush", rush, 0.0, 0.5)
            }
            Op::TapeStop { time } => within("time", time, 0.0, 10.0),
            Op::Slice { start, end } => {
                within("start", start, 0.0, 1.0)?;
                within("end", end, start, 1.0)
            }
        }
    }
}

fn a_minor() -> String {
    "A minor".into()
}
fn one() -> f32 {
    1.0
}
fn middling() -> u8 {
    5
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
        let mut project: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        project.add_missing_section();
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

    pub fn check(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!("unsupported project version {}", self.version));
        }
        if !(40.0..=300.0).contains(&self.bpm) {
            return Err("tempo must be between 40 and 300".into());
        }
        for s in &self.sounds {
            self.lineage(&s.name)?;
            note_number(&s.note)?;
            if !(s.beats > 0.0 && s.beats <= 64.0) {
                return Err(format!("'{}' must last between 0 and 64 beats", s.name));
            }
            for op in s.steps.iter().flat_map(|step| &step.ops) {
                op.check().map_err(|e| format!("'{}': {e}", s.name))?;
            }
        }
        let mut names = HashSet::new();
        for s in &self.sections {
            if s.name.trim().is_empty() || s.name.len() > 40 || !names.insert(&s.name) {
                return Err("each section needs its own name, up to 40 letters".into());
            }
            if !(1..=128).contains(&s.bars) || !(1..=10).contains(&s.energy) {
                return Err(format!("'{}' needs 1-128 bars and energy 1-10", s.name));
            }
        }
        if !(1..=MAX_BARS).contains(&self.total_bars()) {
            return Err(format!("a track is 1 to {MAX_BARS} bars"));
        }
        let tone = |v: f32| (-15.0..=15.0).contains(&v);
        let part = |v: f32| (0.0..=1.0).contains(&v);
        let m = &self.master;
        let faders = [m.drums_db, m.bass_db, m.music_db, m.effects_db];
        if !(faders.into_iter().all(tone)
            && [m.low_db, m.mid_db, m.high_db].into_iter().all(tone)
            && part(m.glue))
        {
            return Err("group and master levels are -15 to 15, glue 0 to 1".into());
        }
        for t in &self.tracks {
            self.sound(&t.sound)?;
            let s = &t.strip;
            if !([s.low_db, s.mid_db, s.high_db].into_iter().all(tone)
                && [s.punch, s.reverb, s.echo].into_iter().all(part))
            {
                return Err(format!(
                    "'{}': tone is -15 to 15; punch, reverb and echo 0 to 1",
                    t.sound
                ));
            }
            if !(-60.0..=12.0).contains(&t.level_db) || !(-1.0..=1.0).contains(&t.pan) {
                return Err(format!("'{}': level is -60 to 12, pan -1 to 1", t.sound));
            }
            for r in &t.ramps {
                r.check()?;
                self.span(&r.section)
                    .ok_or_else(|| format!("there is no section called '{}'", r.section))?;
            }
            for p in &t.parts {
                if self.part_bars(p).is_none() || !(1..=64).contains(&p.every) {
                    return Err(format!("bad bar range or section on track '{}'", t.sound));
                }
                if p.notes.len() > 2048 {
                    return Err("a pattern holds up to 2048 notes".into());
                }
                for (at, length, note, strength) in &p.notes {
                    note_number(note)?;
                    let fits = (0.0..(p.every * 16) as f32).contains(at)
                        && *length > 0.0
                        && *length <= 256.0
                        && (0.0..=1.0).contains(strength);
                    if !fits {
                        return Err(format!(
                            "a note on '{}' is outside its pattern (start 0-{}, strength 0-1)",
                            t.sound,
                            p.every * 16 - 1
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}
