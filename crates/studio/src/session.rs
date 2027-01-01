//! The open project and everything that can be done to it.

pub mod finish;
pub mod ideas;
mod midi;
pub mod recreate;
pub mod track;

use crate::player::Output;
use analysis::{measure, Measures};
use dsp::Stereo;
use engine::patch::Patch;
use engine::SAMPLE_RATE;
use project::{Block, Op, Project, Section, Sound, Step};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use words::WORDS;

const DEMO: &str = include_str!("../../../projects/one-wave.json");
const HISTORY: usize = 200;

#[derive(Serialize, Deserialize, Clone)]
pub struct Change {
    /// What was done.
    pub label: String,
    /// The words that asked for it.
    pub said: String,
    before: Project,
    after: Project,
    /// The sound it touched, for before-and-after.
    sound: Option<String>,
    /// The control, when adjusted by hand, so repeated nudges are one change.
    #[serde(default)]
    hand: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct History {
    undo: Vec<Change>,
    redo: Vec<Change>,
}

struct Variation {
    label: String,
    sound: String,
    project: Project,
}

/// Text for Claude and, sometimes, a picture.
pub struct Reply {
    pub text: String,
    pub picture: Option<Vec<u8>>,
}

impl From<String> for Reply {
    fn from(text: String) -> Self {
        Self {
            text,
            picture: None,
        }
    }
}

pub type Outcome = Result<Reply, String>;

#[derive(Deserialize, JsonSchema)]
pub struct WordUse {
    /// A word from list_words.
    pub word: String,
    /// "a touch", "some" (default) or "a lot".
    pub amount: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct CreateSound {
    pub name: String,
    /// Parent sound. The new sound starts exactly like it. Omit for a bare sine wave.
    pub from: Option<String>,
    /// Note to audition at, such as A1 (deep) or A4. Defaults to the parent's.
    pub note: Option<String>,
    /// Audition length in beats. Defaults to the parent's.
    pub beats: Option<f32>,
    /// The person's own words for what they want.
    pub said: String,
    /// First changes, as words.
    #[serde(default)]
    pub words: Vec<WordUse>,
    /// First changes, as exact controls (applied after the words).
    #[serde(default)]
    pub ops: Vec<Op>,
}

#[derive(Deserialize, JsonSchema)]
pub struct ShapeSound {
    pub sound: String,
    pub said: String,
    pub words: Vec<WordUse>,
    /// From get_project or the last edit.
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct SetControls {
    pub sound: String,
    pub said: String,
    #[serde(default)]
    pub ops: Vec<Op>,
    /// Change the audition note.
    pub note: Option<String>,
    /// Change the audition length in beats.
    pub beats: Option<f32>,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct RemoveStep {
    pub sound: String,
    /// Step number as listed by get_sound, starting at 1.
    pub step: usize,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct SetBlock {
    pub sound: String,
    pub block: Block,
    pub on: bool,
    pub revision: u64,
}

#[derive(Deserialize)]
pub struct HandSet {
    pub sound: String,
    pub op: Op,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct DeleteSound {
    pub sound: String,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct Named {
    pub sound: String,
}

#[derive(Deserialize, JsonSchema, Default)]
pub struct Play {
    /// A sound to play on its own. Omit to play the track.
    pub sound: Option<String>,
    /// One section of the track, repeating. Omit for the whole track.
    pub section: Option<String>,
    /// Play the track at its finished loudness, as it would export.
    pub finished: Option<finish::Style>,
    /// "before" plays it as it was before the last change.
    #[serde(default)]
    pub before: bool,
    /// Play a variation from make_variations, numbered from 1.
    pub variation: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
pub struct Version {
    /// Short description of how this one differs.
    pub label: String,
    #[serde(default)]
    pub words: Vec<WordUse>,
    #[serde(default)]
    pub ops: Vec<Op>,
}

#[derive(Deserialize, JsonSchema)]
pub struct MakeVariations {
    pub sound: String,
    /// Two to four alternatives.
    pub variations: Vec<Version>,
}

#[derive(Deserialize, JsonSchema)]
pub struct ChooseVariation {
    /// Numbered from 1.
    pub number: usize,
    pub said: String,
}

#[derive(Deserialize, JsonSchema, Default)]
pub struct Export {
    /// A sound to export. Omit to export the whole track.
    pub sound: Option<String>,
    /// "club" (loud, the default) or "streaming".
    pub style: Option<finish::Style>,
    /// Any of wav, flac, mp3. Default wav and mp3 for the track, wav for a sound.
    pub formats: Option<Vec<finish::Format>>,
    /// Also save each sound in the track as its own file.
    #[serde(default)]
    pub parts: bool,
}

#[derive(Deserialize, JsonSchema)]
pub struct OpenProject {
    /// Project name. A new name creates a new project.
    pub name: String,
    /// Start a new project as a copy of the "One wave" demo.
    #[serde(default)]
    pub from_demo: bool,
}

pub struct Session {
    dir: PathBuf,
    project: Project,
    history: History,
    revision: u64,
    variations: Vec<Variation>,
    output: Box<dyn Output>,
}

/// Keeps names safe to use as file names.
fn check_name(name: &str) -> Result<(), String> {
    let ok = !name.trim().is_empty()
        && name.len() <= 40
        && name == name.trim()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || " -_".contains(c));
    if ok {
        Ok(())
    } else {
        Err("names use letters, numbers, spaces, - and _ (up to 40)".into())
    }
}

fn blank_sound(name: &str, note: &str) -> Sound {
    Sound {
        name: name.into(),
        from: None,
        note: note.into(),
        beats: 1.0,
        off: Vec::new(),
        steps: Vec::new(),
    }
}

fn blank(name: &str) -> Project {
    let mut sine = blank_sound("Sine", "A3");
    sine.steps.push(Step {
        say: "Start with a pure tone".into(),
        ops: vec![Op::Wave {
            wave: project::Wave::Sine,
        }],
    });
    Project {
        version: 1,
        name: name.into(),
        bpm: 138.0,
        key: "A minor".into(),
        bars: 8,
        sections: vec![Section {
            name: "Loop".into(),
            bars: 8,
            energy: 5,
        }],
        sounds: vec![sine],
        master: Default::default(),
        tracks: Vec::new(),
    }
}

/// Bring `audio` to a common loudness, so louder never passes for better.
fn level(audio: &mut Stereo) {
    let sum: f32 = audio.iter().map(|s| s[0] * s[0] + s[1] * s[1]).sum();
    let rms = (sum / (2 * audio.len().max(1)) as f32).sqrt();
    let peak = dsp::peak(audio);
    if peak > 0.0 {
        let gain = (0.12 / rms).min(engine::CEILING / peak);
        audio.iter_mut().for_each(|s| *s = s.map(|v| v * gain));
    }
}

fn measure_sound(project: &Project, name: &str) -> Result<Measures, String> {
    Ok(measure(&engine::single(project, name)?, SAMPLE_RATE))
}

fn brief(m: &Measures) -> String {
    format!(
        "length {:.2}s, attack {:.0}ms, brightness {:.0}Hz, main pitch {:.0}Hz, low end {:.0}%, hiss {:.2}, width {:.2}",
        m.seconds,
        m.attack_ms,
        m.brightness_hz,
        m.main_hz,
        m.low_share * 100.0,
        m.noisiness,
        m.width
    )
}

/// Append a step made of words, then exact controls, to a sound.
fn add_step(
    project: &mut Project,
    name: &str,
    said: &str,
    words: &[WordUse],
    ops: &[Op],
) -> Result<(), String> {
    let mut patch = Patch::of(project, name, None)?;
    let seconds = project.sound(name)?.beats * 60.0 / project.bpm;
    let mut all = Vec::new();
    for w in words {
        let amount = w.amount.as_deref().unwrap_or("some");
        let new = words::ops(&w.word, amount, &patch, seconds)?;
        new.iter().for_each(|op| patch.apply(op));
        all.extend(new);
    }
    all.extend_from_slice(ops);
    for op in &all {
        op.check()?;
    }
    if all.is_empty() {
        return Ok(());
    }
    let sound = project
        .sounds
        .iter_mut()
        .find(|s| s.name == name)
        .ok_or("no such sound")?;
    sound.steps.push(Step {
        say: said.into(),
        ops: all,
    });
    Ok(())
}

impl Session {
    /// Open the last project used in `dir`, or the demo the first time.
    pub fn open(dir: PathBuf, output: Box<dyn Output>) -> Result<Self, String> {
        fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        let demo = Project::from_json(DEMO)?;
        let mut session = Self {
            dir,
            project: demo.clone(),
            history: History::default(),
            revision: 1,
            variations: Vec::new(),
            output,
        };
        let last = fs::read_to_string(session.dir.join("current.txt")).unwrap_or_default();
        let last = last.trim();
        let found = [last, demo.name.as_str()]
            .into_iter()
            .filter(|n| check_name(n).is_ok() && session.path(n).exists())
            .map(str::to_string)
            .collect::<Vec<_>>();
        let opened = found.iter().any(|name| {
            session
                .load(name)
                .map_err(|e| {
                    // Keep the damaged file for rescue and carry on without it.
                    eprintln!("{e}");
                    let _ = fs::rename(
                        session.path(name),
                        session.path(name).with_extension("damaged"),
                    );
                })
                .is_ok()
        });
        if !opened {
            session.save()?;
        }
        Ok(session)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.trance.json"))
    }

    fn history_path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.history.json"))
    }

    fn load(&mut self, name: &str) -> Result<(), String> {
        let path = self.path(name);
        let text = fs::read_to_string(&path).map_err(|e| format!("cannot read {name}: {e}"))?;
        self.project =
            Project::from_json(&text).map_err(|e| format!("{} is damaged: {e}", path.display()))?;
        // A missing or damaged history only costs undo.
        self.history = fs::read_to_string(self.history_path(name))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        self.variations.clear();
        self.revision += 1;
        Ok(())
    }

    /// Write via a temporary file so a crash cannot leave half a project.
    fn write(&self, path: PathBuf, text: String) -> Result<(), String> {
        let temp = path.with_extension("tmp");
        fs::write(&temp, text)
            .and_then(|()| fs::rename(&temp, &path))
            .map_err(|e| format!("could not save {}: {e}", path.display()))
    }

    fn save(&self) -> Result<(), String> {
        let json = |e: serde_json::Error| e.to_string();
        let name = &self.project.name;
        self.write(
            self.path(name),
            serde_json::to_string_pretty(&self.project).map_err(json)?,
        )?;
        self.write(
            self.history_path(name),
            serde_json::to_string(&self.history).map_err(json)?,
        )?;
        self.write(self.dir.join("current.txt"), name.clone())
    }

    fn check_revision(&self, revision: u64) -> Result<(), String> {
        if revision == self.revision {
            Ok(())
        } else {
            Err(format!(
                "the project has changed since you looked (now revision {}). Call get_project and get_sound, then try again",
                self.revision
            ))
        }
    }

    fn find(&self, name: &str) -> Result<&Sound, String> {
        self.project.sound(name).map_err(|e| {
            let close = self
                .project
                .sounds
                .iter()
                .find(|s| s.name.to_lowercase().contains(&name.to_lowercase()));
            match close {
                Some(s) => format!("{e}. Did you mean '{}'?", s.name),
                None => {
                    let all: Vec<&str> = self
                        .project
                        .sounds
                        .iter()
                        .map(|s| s.name.as_str())
                        .collect();
                    format!("{e}. Sounds here: {}", all.join(", "))
                }
            }
        })
    }

    /// Make `after` the project, remembering how to get back.
    fn commit(
        &mut self,
        after: Project,
        label: String,
        said: String,
        sound: Option<String>,
    ) -> Result<(), String> {
        after.check()?;
        self.history.undo.push(Change {
            label,
            said,
            before: std::mem::replace(&mut self.project, after.clone()),
            after,
            sound,
            hand: None,
        });
        if self.history.undo.len() > HISTORY {
            self.history.undo.remove(0);
        }
        self.history.redo.clear();
        self.variations.clear();
        self.revision += 1;
        self.save()
    }

    fn start_playing(&mut self, mut audio: Stereo, looping: bool) {
        level(&mut audio);
        self.output.play(audio, looping);
    }

    fn play_sound(&mut self, name: &str) -> Result<(), String> {
        let audio = engine::audition(&self.project, name, None)?;
        self.start_playing(audio, false);
        Ok(())
    }

    /// Report what an edit did, and play the result.
    fn edited(&mut self, name: &str, before: Option<Measures>, words: &[WordUse]) -> Outcome {
        let after = measure_sound(&self.project, name)?;
        let mut text = format!("Done and playing. Revision {}.\n", self.revision);
        if let Some(b) = before {
            text += &format!("Before: {}\n", brief(&b));
            for w in words {
                let expect = WORDS.iter().find(|x| x.name == w.word).map(|x| x.expect);
                if expect.and_then(|e| e.met(&b, &after)) == Some(false) {
                    text += &format!(
                        "Warning: '{}' barely changed this sound. Say so, or use set_controls.\n",
                        w.word
                    );
                }
            }
        }
        text += &format!("Now: {}", brief(&after));
        if after.peak_db < -60.0 {
            text += "\nWarning: the sound is now silent.";
        }
        self.play_sound(name)?;
        Ok(text.into())
    }

    pub fn get_project(&self) -> Outcome {
        let sounds: Vec<_> = self
            .project
            .sounds
            .iter()
            .map(|s| serde_json::json!({"name": s.name, "from": s.from, "note": s.note, "steps": s.steps.len()}))
            .collect();
        let recent: Vec<&str> = self
            .history
            .undo
            .iter()
            .rev()
            .take(5)
            .map(|c| c.label.as_str())
            .collect();
        Ok(serde_json::json!({
            "project": self.project.name,
            "revision": self.revision,
            "tempo": self.project.bpm,
            "sounds": sounds,
            "has_loop": !self.project.tracks.is_empty(),
            "key": self.project.key,
            "their_taste": self.taste_summary(),
            "recent_changes_newest_first": recent,
        })
        .to_string()
        .into())
    }

    pub fn get_sound(&self, a: Named) -> Outcome {
        let sound = self.find(&a.sound)?;
        let lineage: Vec<&str> = self
            .project
            .lineage(&a.sound)?
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        let steps: Vec<_> = sound
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| serde_json::json!({"step": i + 1, "said": s.say, "controls": s.ops}))
            .collect();
        let patch = Patch::of(&self.project, &a.sound, None)?;
        Ok(serde_json::json!({
            "name": sound.name,
            "lineage_oldest_first": lineage,
            "note": sound.note,
            "beats": sound.beats,
            "own_steps": steps,
            "resulting_settings": format!("{patch:?}"),
            "revision": self.revision,
        })
        .to_string()
        .into())
    }

    pub fn list_words(&self) -> Outcome {
        let lines: Vec<String> = WORDS
            .iter()
            .map(|w| format!("{}: {}", w.name, w.does))
            .collect();
        Ok(format!("Amounts: a touch, some, a lot.\n{}", lines.join("\n")).into())
    }

    pub fn create_sound(&mut self, a: CreateSound) -> Outcome {
        check_name(&a.name)?;
        if self.project.sound(&a.name).is_ok() {
            return Err(format!("there is already a sound called '{}'", a.name));
        }
        let parent = match &a.from {
            Some(p) => Some(self.find(p)?.clone()),
            None => None,
        };
        let inherit = parent.as_ref();
        let note = a
            .note
            .or_else(|| inherit.map(|p| p.note.clone()))
            .unwrap_or_else(|| "A3".into());
        project::note_number(&note)?;
        let mut after = self.project.clone();
        after.sounds.push(Sound {
            name: a.name.clone(),
            from: a.from.clone(),
            note,
            beats: a.beats.or_else(|| inherit.map(|p| p.beats)).unwrap_or(1.0),
            steps: Vec::new(),
            off: inherit.map(|p| p.off.clone()).unwrap_or_default(),
        });
        add_step(&mut after, &a.name, &a.said, &a.words, &a.ops)?;
        let label = match &a.from {
            Some(p) => format!("Made {} from {p}", a.name),
            None => format!("Made {}", a.name),
        };
        let before = a
            .from
            .as_deref()
            .map(|p| measure_sound(&self.project, p))
            .transpose()?;
        self.commit(after, label, a.said, Some(a.name.clone()))?;
        self.edited(&a.name, before, &a.words)
    }

    fn change(
        &mut self,
        sound: &str,
        said: String,
        words: Vec<WordUse>,
        ops: Vec<Op>,
        note: Option<String>,
        beats: Option<f32>,
    ) -> Outcome {
        self.find(sound)?;
        let before = measure_sound(&self.project, sound)?;
        let mut after = self.project.clone();
        for s in after.sounds.iter_mut().filter(|s| s.name == sound) {
            if let Some(n) = &note {
                s.note = n.clone();
            }
            if let Some(b) = beats {
                s.beats = b;
            }
        }
        add_step(&mut after, sound, &said, &words, &ops)?;
        let names: Vec<&str> = words.iter().map(|w| w.word.as_str()).collect();
        let label = if names.is_empty() {
            format!("Changed {sound}")
        } else {
            format!("Made {sound} {}", names.join(" and "))
        };
        self.commit(after, label, said, Some(sound.into()))?;
        self.edited(sound, Some(before), &words)
    }

    pub fn shape_sound(&mut self, a: ShapeSound) -> Outcome {
        self.check_revision(a.revision)?;
        if a.words.is_empty() {
            return Err("give at least one word from list_words".into());
        }
        let words: Vec<String> = a.words.iter().map(|w| w.word.clone()).collect();
        let reply = self.change(&a.sound, a.said, a.words, Vec::new(), None, None)?;
        self.count_words(words.iter().map(String::as_str));
        Ok(reply)
    }

    pub fn set_controls(&mut self, a: SetControls) -> Outcome {
        self.check_revision(a.revision)?;
        if a.ops.is_empty() && a.note.is_none() && a.beats.is_none() {
            return Err("nothing to change: give ops, note or beats".into());
        }
        self.change(&a.sound, a.said, Vec::new(), a.ops, a.note, a.beats)
    }

    pub fn remove_step(&mut self, a: RemoveStep) -> Outcome {
        self.check_revision(a.revision)?;
        let count = self.find(&a.sound)?.steps.len();
        if a.step < 1 || a.step > count {
            return Err(format!("'{}' has {count} steps of its own", a.sound));
        }
        let before = measure_sound(&self.project, &a.sound)?;
        let mut after = self.project.clone();
        for s in after.sounds.iter_mut().filter(|s| s.name == a.sound) {
            s.steps.remove(a.step - 1);
        }
        let label = format!("Removed step {} of {}", a.step, a.sound);
        self.commit(after, label.clone(), label, Some(a.sound.clone()))?;
        self.edited(&a.sound, Some(before), &[])
    }

    pub fn set_block(&mut self, a: SetBlock) -> Outcome {
        self.check_revision(a.revision)?;
        self.find(&a.sound)?;
        let before = measure_sound(&self.project, &a.sound)?;
        let mut after = self.project.clone();
        for s in after.sounds.iter_mut().filter(|s| s.name == a.sound) {
            s.off.retain(|b| *b != a.block);
            if !a.on {
                s.off.push(a.block);
            }
        }
        let label = format!(
            "Turned {:?} {} for {}",
            a.block,
            if a.on { "on" } else { "off" },
            a.sound
        );
        self.commit(after, label.clone(), label, Some(a.sound.clone()))?;
        self.edited(&a.sound, Some(before), &[])
    }

    /// One control moved on screen. Returns the new revision.
    pub fn hand_set(&mut self, a: HandSet) -> Result<u64, String> {
        self.check_revision(a.revision)?;
        self.find(&a.sound)?;
        a.op.check()?;
        let kind = serde_json::to_value(&a.op)
            .ok()
            .and_then(|v| v["op"].as_str().map(str::to_string))
            .ok_or("unreadable control")?;
        let same = |o: &Op| std::mem::discriminant(o) == std::mem::discriminant(&a.op);
        let mut after = self.project.clone();
        let sound = after
            .sounds
            .iter_mut()
            .find(|s| s.name == a.sound)
            .ok_or("no such sound")?;
        // Another nudge of the same control updates the last step.
        let again = !matches!(a.op, Op::Reverse)
            && self.history.undo.last().is_some_and(|c| {
                c.sound.as_deref() == Some(a.sound.as_str()) && c.hand.as_deref() == Some(&kind)
            });
        match sound.steps.last_mut() {
            Some(step) if again && step.ops.iter().any(same) => {
                step.ops.retain(|o| !same(o));
                step.ops.push(a.op.clone());
                after.check()?;
                self.project = after.clone();
                if let Some(last) = self.history.undo.last_mut() {
                    last.after = after;
                }
                self.history.redo.clear();
                self.variations.clear();
                self.revision += 1;
                self.save()?;
            }
            _ => {
                let said = format!("By hand: {}", kind.replace('_', " "));
                sound.steps.push(Step {
                    say: said.clone(),
                    ops: vec![a.op.clone()],
                });
                let label = format!("Adjusted {} of {}", kind.replace('_', " "), a.sound);
                self.commit(after, label, said, Some(a.sound.clone()))?;
                if let Some(last) = self.history.undo.last_mut() {
                    last.hand = Some(kind);
                }
                self.save()?;
            }
        }
        Ok(self.revision)
    }

    pub fn delete_sound(&mut self, a: DeleteSound) -> Outcome {
        self.check_revision(a.revision)?;
        self.find(&a.sound)?;
        let shapes =
            |o: &Op| matches!(o, Op::Vocode { with, mix } if with == &a.sound && *mix > 0.0);
        if let Some(user) = self
            .project
            .sounds
            .iter()
            .find(|s| s.name != a.sound && s.steps.iter().any(|t| t.ops.iter().any(shapes)))
        {
            return Err(format!(
                "'{}' is shaped by '{}'; turn that off first",
                user.name, a.sound
            ));
        }
        let children: Vec<&str> = self
            .project
            .sounds
            .iter()
            .filter(|s| s.from.as_deref() == Some(a.sound.as_str()))
            .map(|s| s.name.as_str())
            .collect();
        if !children.is_empty() {
            return Err(format!(
                "{} were made from '{}'; delete those first",
                children.join(", "),
                a.sound
            ));
        }
        if self.project.tracks.iter().any(|t| t.sound == a.sound) {
            return Err(format!(
                "'{}' is used in the track; take it out with clear_pattern first",
                a.sound
            ));
        }
        let mut after = self.project.clone();
        after.sounds.retain(|s| s.name != a.sound);
        let label = format!("Deleted {}", a.sound);
        self.commit(after, label.clone(), label.clone(), None)?;
        Ok(format!("{label}. Undo brings it back. Revision {}.", self.revision).into())
    }

    pub fn analyze(&self, a: Named) -> Outcome {
        self.find(&a.sound)?;
        let audio = engine::single(&self.project, &a.sound)?;
        let m = measure(&audio, SAMPLE_RATE);
        Ok(Reply {
            text: format!(
                "{}\n{}\nPicture: waveform on top; below, frequencies 20Hz (bottom) to 20kHz (top) over time.",
                a.sound,
                serde_json::to_string(&m).map_err(|e| e.to_string())?
            ),
            picture: Some(analysis::picture(&audio, SAMPLE_RATE)),
        })
    }

    pub fn play(&mut self, a: Play) -> Outcome {
        if let Some(n) = a.variation {
            let v = n
                .checked_sub(1)
                .and_then(|i| self.variations.get(i))
                .ok_or("there is no variation with that number")?;
            let audio = engine::audition(&v.project, &v.sound, None)?;
            let label = v.label.clone();
            self.start_playing(audio, false);
            return Ok(format!("Playing variation {n}: {label}").into());
        }
        let when = if a.before { "as it was before" } else { "now" };
        let Some(name) = a.sound else {
            self.play_track(
                a.before,
                a.section.as_deref(),
                a.section.is_some(),
                a.finished,
            )?;
            let what = a.section.unwrap_or_else(|| "the whole track".into());
            return Ok(format!("Playing {what} {when}.").into());
        };
        let project = match a.before {
            true => {
                &self
                    .history
                    .undo
                    .last()
                    .ok_or("nothing has changed yet")?
                    .before
            }
            false => &self.project,
        };
        project.sound(&name)?;
        let audio = engine::audition(project, &name, None)?;
        self.start_playing(audio, false);
        Ok(format!("Playing {name} {when}.").into())
    }

    pub fn stop(&mut self) -> Outcome {
        self.output.stop();
        Ok("Stopped.".to_string().into())
    }

    pub fn make_variations(&mut self, a: MakeVariations) -> Outcome {
        self.find(&a.sound)?;
        if !(2..=4).contains(&a.variations.len()) {
            return Err("give two to four variations".into());
        }
        let mut made = Vec::new();
        let mut text = String::new();
        let mut reel = Stereo::new();
        for (i, v) in a.variations.into_iter().enumerate() {
            let mut project = self.project.clone();
            add_step(&mut project, &a.sound, &v.label, &v.words, &v.ops)?;
            text += &format!(
                "{}. {}: {}\n",
                i + 1,
                v.label,
                brief(&measure_sound(&project, &a.sound)?)
            );
            let mut audio = engine::audition(&project, &a.sound, None)?;
            level(&mut audio);
            reel.extend(audio);
            reel.extend(vec![[0.0; 2]; SAMPLE_RATE as usize / 2]);
            made.push(Variation {
                label: v.label,
                sound: a.sound.clone(),
                project,
            });
        }
        self.variations = made;
        self.output.play(reel, false);
        Ok(
            format!("Playing them in order. Nothing is changed until one is chosen.\n{text}")
                .into(),
        )
    }

    pub fn choose_variation(&mut self, a: ChooseVariation) -> Outcome {
        let index = a
            .number
            .checked_sub(1)
            .filter(|i| *i < self.variations.len())
            .ok_or("there is no variation with that number; anything edited since clears them")?;
        let v = self.variations.swap_remove(index);
        let label = format!("Chose '{}' for {}", v.label, v.sound);
        self.commit(v.project, label.clone(), a.said, Some(v.sound.clone()))?;
        self.play_sound(&v.sound)?;
        Ok(format!("{label}. Revision {}.", self.revision).into())
    }

    pub fn undo(&mut self) -> Outcome {
        let change = self.history.undo.pop().ok_or("there is nothing to undo")?;
        self.project = change.before.clone();
        let text = format!("Undid: {}", change.label);
        self.history.redo.push(change);
        self.revision += 1;
        self.variations.clear();
        self.save()?;
        Ok(format!("{text}. Revision {}.", self.revision).into())
    }

    pub fn redo(&mut self) -> Outcome {
        let change = self.history.redo.pop().ok_or("there is nothing to redo")?;
        self.project = change.after.clone();
        let text = format!("Redid: {}", change.label);
        self.history.undo.push(change);
        self.revision += 1;
        self.variations.clear();
        self.save()?;
        Ok(format!("{text}. Revision {}.", self.revision).into())
    }

    pub fn list_history(&self) -> Outcome {
        let lines: Vec<String> = self
            .history
            .undo
            .iter()
            .rev()
            .take(30)
            .map(|c| format!("{} (asked: {})", c.label, c.said))
            .collect();
        Ok(if lines.is_empty() {
            "No changes yet.".to_string().into()
        } else {
            format!("Newest first:\n{}", lines.join("\n")).into()
        })
    }

    pub fn list_projects(&self) -> Outcome {
        let names = self.project_names().join(", ");
        Ok(format!("Open: {}. All: {names}", self.project.name).into())
    }

    pub fn open_project(&mut self, a: OpenProject) -> Outcome {
        check_name(&a.name)?;
        self.output.stop();
        if self.path(&a.name).exists() {
            self.load(&a.name)?;
        } else {
            self.project = if a.from_demo {
                let mut p = Project::from_json(DEMO)?;
                p.name = a.name.clone();
                p
            } else {
                blank(&a.name)
            };
            self.history = History::default();
            self.variations.clear();
            self.revision += 1;
        }
        self.save()?;
        self.get_project()
    }

    fn project_names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .filter_map(|f| f.ok()?.file_name().into_string().ok())
            .filter_map(|f| f.strip_suffix(".trance.json").map(str::to_string))
            .collect();
        names.sort();
        names
    }

    /// What the window shows.
    pub fn view(&self, selected: &str) -> serde_json::Value {
        let selected = self
            .project
            .sound(selected)
            .or_else(|_| self.project.sounds.last().ok_or_else(String::new))
            .ok();
        let patch = selected.and_then(|s| Patch::of(&self.project, &s.name, None).ok());
        let sounds: Vec<_> = self
            .project
            .sounds
            .iter()
            .map(|s| {
                let depth = self.project.lineage(&s.name).map_or(1, |l| l.len()) - 1;
                serde_json::json!({"name": s.name, "depth": depth})
            })
            .collect();
        let steps: Vec<_> = selected
            .iter()
            .flat_map(|s| &s.steps)
            .map(|s| serde_json::json!({"said": s.say}))
            .collect();
        let variations: Vec<_> = self.variations.iter().map(|v| &v.label).collect();
        let sections: Vec<_> = self.project.sections.iter().collect();
        serde_json::json!({
            "project": self.project.name,
            "projects": self.project_names(),
            "tempo": self.project.bpm,
            "revision": self.revision,
            "playing": self.output.is_playing(),
            "has_loop": !self.project.tracks.is_empty(),
            "sections": sections,
            "lanes": self.project.tracks,
            "master": self.project.master,
            "key": self.project.key,
            "references": self.references(),
            "sounds": sounds,
            "selected": selected.map(|s| &s.name),
            "from": selected.and_then(|s| s.from.as_ref()),
            "note": selected.map(|s| &s.note),
            "beats": selected.map(|s| s.beats),
            "off": selected.map(|s| &s.off),
            "controls": patch.as_ref().map(Patch::settings),
            "reversed": patch.as_ref().is_some_and(Patch::reversed),
            "steps": steps,
            "variations": variations,
            "last": self.history.undo.last().map(|c| serde_json::json!({"label": c.label, "sound": c.sound})),
            "can_undo": !self.history.undo.is_empty(),
            "can_redo": !self.history.redo.is_empty(),
        })
    }

    pub fn picture(&self, name: &str) -> Result<Vec<u8>, String> {
        let audio = engine::single(&self.project, name)?;
        Ok(analysis::picture(&audio, SAMPLE_RATE))
    }
}
