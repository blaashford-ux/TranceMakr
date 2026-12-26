//! Building the track: sections, patterns, levels, changes over time, transitions.

use super::finish::Style;
use super::{blank_sound, check_name, Outcome, Session};
use engine::patch::Patch;
use project::{Automate, FilterKind, Group, Op, Part, Project, Ramp, Section, Step, Track};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
pub struct SectionSpec {
    pub name: String,
    pub bars: u32,
    /// 1 (calm) to 10 (everything). Default 5.
    pub energy: Option<u8>,
    /// Its old name, when renaming, so its patterns come with it.
    pub was: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct SetArrangement {
    /// Every section of the track, in order.
    pub sections: Vec<SectionSpec>,
    /// Beats per minute, to change it.
    pub tempo: Option<f32>,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct WritePattern {
    pub sound: String,
    pub section: String,
    /// Rhythm, one string of 16 characters per bar: x hit, o soft hit, - hold
    /// the previous hit longer, . rest. For example "x...x...x...x...".
    pub steps: Option<Vec<String>>,
    /// Note that `steps` plays. Defaults to the sound's own.
    pub note: Option<String>,
    /// For melodies and chords: [start in sixteenths, length in sixteenths,
    /// note such as "A3", strength 0-1].
    pub notes: Option<Vec<(f32, f32, String, f32)>>,
    /// Bars before the pattern repeats, when giving `notes`. Default 1.
    pub every: Option<u32>,
    /// First bar within the section (default 1).
    pub from_bar: Option<u32>,
    /// Last bar within the section (default: its end).
    pub to_bar: Option<u32>,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct ClearPattern {
    pub sound: String,
    /// Omit to take the sound out of the whole track.
    pub section: Option<String>,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct SetMix {
    pub sound: String,
    /// -60 (silent) to 12. The kick usually sits near -3.
    pub level_db: Option<f32>,
    /// -1 (left) to 1 (right).
    pub pan: Option<f32>,
    /// Tone in decibels, -15 to 15.
    pub low_db: Option<f32>,
    pub mid_db: Option<f32>,
    pub high_db: Option<f32>,
    /// 0 to 1: thicker, more even hits.
    pub punch: Option<f32>,
    /// 0 to 1: send to the shared room.
    pub reverb: Option<f32>,
    /// 0 to 1: send to the shared echo.
    pub echo: Option<f32>,
    pub mute: Option<bool>,
    /// Which group fader it follows.
    pub group: Option<Group>,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct SetMaster {
    /// Group faders, -15 to 15 dB.
    pub drums_db: Option<f32>,
    pub bass_db: Option<f32>,
    pub music_db: Option<f32>,
    pub effects_db: Option<f32>,
    /// Tone of the whole mix, -15 to 15 dB (stay within a few).
    pub low_db: Option<f32>,
    pub mid_db: Option<f32>,
    pub high_db: Option<f32>,
    /// 0 to 1: gentle compression that holds the mix together.
    pub glue: Option<f32>,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct SetRamp {
    /// Omit to change every sound in the track.
    pub sound: Option<String>,
    pub section: String,
    pub what: Automate,
    /// Value at the start and end of the section: decibels for level, hertz for
    /// lowpass and highpass. Give the resting value twice (level 0, lowpass
    /// 20000, highpass 20) to remove the change.
    pub from: f32,
    pub to: f32,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Transition {
    /// Climbing noise over the bars before the section.
    Riser,
    /// Sinking noise as the section starts.
    Fall,
    /// A deep boom on the first beat.
    Impact,
    /// A clap roll that speeds up into the section.
    Roll,
    /// A backwards cymbal sucking into the section.
    Reverse,
}

#[derive(Deserialize, JsonSchema)]
pub struct AddTransition {
    pub kind: Transition,
    /// The section it leads into.
    pub into: String,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct GetPattern {
    pub sound: String,
    pub section: String,
}

/// A starting level suited to what the sound is for.
fn usual_level(sound: &str) -> f32 {
    let name = sound.to_lowercase();
    [
        ("kick", -3.0),
        ("bass", -8.0),
        ("clap", -7.0),
        ("snare", -7.0),
        ("roll", -10.0),
        ("hat", -9.0),
        ("cymbal", -10.0),
        ("crash", -10.0),
        ("lead", -6.0),
        ("melody", -10.0),
        ("pad", -15.0),
        ("riser", -13.0),
        ("fall", -13.0),
        ("impact", -8.0),
        ("reverse", -14.0),
    ]
    .iter()
    .find(|(word, _)| name.contains(word))
    .map_or(-10.0, |(_, db)| *db)
}

fn from_steps(bars: &[String], note: &str) -> Result<Vec<(f32, f32, String, f32)>, String> {
    let mut notes: Vec<(f32, f32, String, f32)> = Vec::new();
    for (bar, text) in bars.iter().enumerate() {
        let cells: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
        if cells.len() != 16 {
            return Err(format!(
                "each bar needs 16 steps; '{text}' has {}",
                cells.len()
            ));
        }
        let mut holding = false;
        for (i, c) in cells.into_iter().enumerate() {
            let at = (bar * 16 + i) as f32;
            match c {
                'x' | 'o' => {
                    let strength = if c == 'x' { 1.0 } else { 0.6 };
                    notes.push((at, 1.0, note.into(), strength));
                    holding = true;
                }
                '-' if holding => {
                    if let Some(last) = notes.last_mut() {
                        last.1 += 1.0;
                    }
                }
                '.' => holding = false,
                _ => return Err(format!("'{text}': use x, o, - (after a hit) and .")),
            }
        }
    }
    Ok(notes)
}

fn lane<'a>(project: &'a mut Project, sound: &str) -> &'a mut Track {
    let index = match project.tracks.iter().position(|t| t.sound == sound) {
        Some(i) => i,
        None => {
            project.tracks.push(Track {
                sound: sound.into(),
                level_db: usual_level(sound),
                pan: 0.0,
                parts: Vec::new(),
                ramps: Vec::new(),
                strip: Default::default(),
            });
            project.tracks.len() - 1
        }
    };
    &mut project.tracks[index]
}

/// Put `part` on a sound's lane in place of whatever it overlaps.
fn place(project: &mut Project, sound: &str, part: Part) {
    let new = project.part_bars(&part);
    let keep: Vec<bool> = project
        .tracks
        .iter()
        .filter(|t| t.sound == sound)
        .flat_map(|t| &t.parts)
        .map(|old| match (project.part_bars(old), new) {
            (Some(a), Some(b)) => a.1 < b.0 || a.0 > b.1,
            _ => true,
        })
        .collect();
    let track = lane(project, sound);
    let mut keep = keep.into_iter();
    track.parts.retain(|_| keep.next().unwrap_or(true));
    track.parts.push(part);
}

fn section_part(
    section: &str,
    from: u32,
    to: u32,
    every: u32,
    notes: Vec<(f32, f32, String, f32)>,
) -> Part {
    Part {
        section: Some(section.into()),
        from,
        to,
        every,
        notes,
    }
}

/// The controls of a ready-made transition sound lasting `seconds`.
fn transition_sound(kind: Transition, seconds: f32) -> Vec<Op> {
    let noise = Op::Fm {
        ratio: 1.414,
        amount: 4.0,
        feedback: 1.4,
        decay: 0.0,
    };
    let filter = |kind, from, to, time, resonance| Op::Filter {
        kind,
        from,
        to,
        time,
        resonance,
    };
    let shape = |attack, decay, sustain, release| Op::Shape {
        attack,
        decay,
        sustain,
        release,
    };
    let pitch = |from, to, time| Op::Pitch { from, to, time };
    let long = seconds.min(30.0);
    match kind {
        Transition::Riser => vec![
            noise,
            pitch(0.0, 24.0, long),
            filter(FilterKind::Band, 500.0, 9000.0, long, 0.45),
            Op::LowCut { hz: 900.0 },
            shape(long * 0.97, 0.1, 1.0, 0.05),
        ],
        Transition::Fall => vec![
            noise,
            pitch(12.0, -24.0, long),
            filter(FilterKind::Low, 9000.0, 300.0, long, 0.3),
            shape(0.01, long, 0.0, 0.1),
        ],
        Transition::Impact => vec![
            pitch(24.0, 0.0, 0.25),
            Op::Drive { amount: 0.5 },
            shape(0.002, 1.6, 0.0, 0.3),
            Op::Room {
                size: 0.8,
                mix: 0.4,
            },
        ],
        Transition::Roll => vec![
            noise,
            filter(FilterKind::Band, 1800.0, 1800.0, 0.0, 0.3),
            Op::LowCut { hz: 500.0 },
            shape(0.001, 0.09, 0.0, 0.03),
        ],
        Transition::Reverse => vec![
            Op::Fm {
                ratio: 1.414,
                amount: 7.0,
                feedback: 1.6,
                decay: 0.0,
            },
            Op::Ring {
                ratio: 2.756,
                mix: 0.8,
            },
            Op::LowCut { hz: 4000.0 },
            shape(0.001, long, 0.0, 0.02),
            Op::Reverse,
        ],
    }
}

impl Session {
    fn section(&self, name: &str) -> Result<(u32, u32), String> {
        self.project.span(name).ok_or_else(|| {
            let all: Vec<&str> = self
                .project
                .sections
                .iter()
                .map(|s| s.name.as_str())
                .collect();
            format!(
                "there is no section called '{name}'. Sections: {}",
                all.join(", ")
            )
        })
    }

    /// Save a change to the track, then play the section it affects.
    fn arranged(&mut self, after: Project, label: String, play: Option<String>) -> Outcome {
        self.commit(after, label.clone(), label.clone(), None)?;
        let mut text = format!("{label}. Revision {}.", self.revision);
        if let Some(section) = play {
            if !self.project.tracks.is_empty() {
                self.play_track(false, Some(&section), false, None)?;
                text += &format!(" Playing {section}.");
            }
        }
        Ok(text.into())
    }

    /// Render and play the track or one section of it.
    pub(super) fn play_track(
        &mut self,
        before: bool,
        section: Option<&str>,
        looping: bool,
        finished: Option<Style>,
    ) -> Result<(), String> {
        let project = match before {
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
        if project.tracks.is_empty() {
            return Err(
                "the track is empty; write a pattern first, or name a sound to play".into(),
            );
        }
        let bars = match section {
            Some(name) => {
                let (first, length) = project
                    .span(name)
                    .ok_or_else(|| format!("there is no section called '{name}'"))?;
                Some((first, first + length - 1))
            }
            None => None,
        };
        let audio = engine::render(
            project,
            &engine::Options {
                bars,
                finish: finished.map(Style::target),
                ..Default::default()
            },
        )?
        .audio;
        self.output.play(audio, looping);
        Ok(())
    }

    pub fn get_track(&self) -> Outcome {
        let sections: Vec<_> = self
            .project
            .sections
            .iter()
            .map(|s| {
                let first = self.project.span(&s.name).map(|x| x.0);
                serde_json::json!({"name": s.name, "bars": s.bars, "first_bar": first, "energy": s.energy})
            })
            .collect();
        let lanes: Vec<_> = self
            .project
            .tracks
            .iter()
            .map(|t| {
                let plays: Vec<String> = t
                    .parts
                    .iter()
                    .filter_map(|p| {
                        let (a, b) = self.project.part_bars(p)?;
                        Some(format!(
                            "{} (bars {a}-{b}, {} notes per {} bar)",
                            p.section.as_deref().unwrap_or("-"),
                            p.notes.len(),
                            p.every
                        ))
                    })
                    .collect();
                serde_json::json!({"sound": t.sound, "level_db": t.level_db, "pan": t.pan, "plays": plays, "changes_over_time": t.ramps, "strip": t.strip})
            })
            .collect();
        let bars = self.project.total_bars();
        let seconds = bars as f32 * 240.0 / self.project.bpm;
        Ok(serde_json::json!({
            "tempo": self.project.bpm,
            "bars": bars,
            "length": format!("{}:{:02}", seconds as u32 / 60, seconds as u32 % 60),
            "sections": sections,
            "lanes": lanes,
            "master": self.project.master,
            "revision": self.revision,
        })
        .to_string()
        .into())
    }

    pub fn get_pattern(&self, a: GetPattern) -> Outcome {
        self.find(&a.sound)?;
        self.section(&a.section)?;
        let parts: Vec<_> = self
            .project
            .tracks
            .iter()
            .filter(|t| t.sound == a.sound)
            .flat_map(|t| &t.parts)
            .filter(|p| p.section.as_deref() == Some(a.section.as_str()))
            .collect();
        serde_json::to_string(&parts)
            .map(Into::into)
            .map_err(|e| e.to_string())
    }

    pub fn set_arrangement(&mut self, a: SetArrangement) -> Outcome {
        self.check_revision(a.revision)?;
        if a.sections.is_empty() {
            return Err("a track needs at least one section".into());
        }
        let mut after = self.project.clone();
        if let Some(tempo) = a.tempo {
            after.bpm = tempo;
        }
        // Old name -> new name, for every section that carries on.
        let kept: Vec<(String, String)> = a
            .sections
            .iter()
            .map(|s| {
                (
                    s.was.clone().unwrap_or_else(|| s.name.clone()),
                    s.name.clone(),
                )
            })
            .filter(|(old, _)| self.project.span(old).is_some())
            .collect();
        let renamed = |old: &str| kept.iter().find(|k| k.0 == old).map(|k| k.1.clone());
        for track in &mut after.tracks {
            track.parts.retain_mut(|p| match p.section.as_deref() {
                Some(old) => renamed(old).map(|new| p.section = Some(new)).is_some(),
                None => true,
            });
            track
                .ramps
                .retain_mut(|r| renamed(&r.section).map(|new| r.section = new).is_some());
        }
        after.tracks.retain(|t| !t.parts.is_empty());
        after.sections = a
            .sections
            .into_iter()
            .map(|s| Section {
                name: s.name,
                bars: s.bars,
                energy: s.energy.unwrap_or(5),
            })
            .collect();
        // Parts that started past the end of a shortened section go.
        let template = after.clone();
        for track in &mut after.tracks {
            track.parts.retain(|p| template.part_bars(p).is_some());
        }
        let dropped: Vec<&str> = self
            .project
            .sections
            .iter()
            .filter(|s| renamed(&s.name).is_none())
            .map(|s| s.name.as_str())
            .collect();
        let mut label = "Changed the arrangement".to_string();
        if !dropped.is_empty() {
            label += &format!(" (removed {} and what played there)", dropped.join(", "));
        }
        self.arranged(after, label, None)
    }

    pub fn write_pattern(&mut self, a: WritePattern) -> Outcome {
        self.check_revision(a.revision)?;
        let sound_note = self.find(&a.sound)?.note.clone();
        let (_, length) = self.section(&a.section)?;
        let (notes, every) = match (a.steps, a.notes) {
            (Some(bars), None) => {
                let every = bars.len() as u32;
                let note = a.note.unwrap_or(sound_note);
                (from_steps(&bars, &note)?, every)
            }
            (None, Some(notes)) => (notes, a.every.unwrap_or(1)),
            _ => return Err("give either steps (rhythm) or notes, not both".into()),
        };
        if notes.is_empty() {
            return Err("that pattern is silent; use clear_pattern to remove one".into());
        }
        let from = a.from_bar.unwrap_or(1);
        let to = a.to_bar.unwrap_or(0);
        if from < 1 || from > length || (to != 0 && (to < from || to > length)) {
            return Err(format!("'{}' has bars 1 to {length}", a.section));
        }
        let mut after = self.project.clone();
        place(
            &mut after,
            &a.sound,
            section_part(&a.section, from, to, every.max(1), notes),
        );
        let label = format!("{} plays in {}", a.sound, a.section);
        self.arranged(after, label, Some(a.section))
    }

    pub fn clear_pattern(&mut self, a: ClearPattern) -> Outcome {
        self.check_revision(a.revision)?;
        self.find(&a.sound)?;
        let mut after = self.project.clone();
        match &a.section {
            Some(section) => {
                self.section(section)?;
                for t in after.tracks.iter_mut().filter(|t| t.sound == a.sound) {
                    t.parts
                        .retain(|p| p.section.as_deref() != Some(section.as_str()));
                }
                after.tracks.retain(|t| !t.parts.is_empty());
            }
            None => after.tracks.retain(|t| t.sound != a.sound),
        }
        let place = a.section.as_deref().unwrap_or("the track");
        let label = format!("Took {} out of {place}", a.sound);
        self.arranged(after, label, a.section.clone())
    }

    pub fn set_mix(&mut self, a: SetMix) -> Outcome {
        self.check_revision(a.revision)?;
        if !self.project.tracks.iter().any(|t| t.sound == a.sound) {
            return Err(format!("'{}' is not in the track yet", a.sound));
        }
        let mut after = self.project.clone();
        let track = lane(&mut after, &a.sound);
        track.level_db = a.level_db.unwrap_or(track.level_db);
        track.pan = a.pan.unwrap_or(track.pan);
        let strip = &mut track.strip;
        strip.low_db = a.low_db.unwrap_or(strip.low_db);
        strip.mid_db = a.mid_db.unwrap_or(strip.mid_db);
        strip.high_db = a.high_db.unwrap_or(strip.high_db);
        strip.punch = a.punch.unwrap_or(strip.punch);
        strip.reverb = a.reverb.unwrap_or(strip.reverb);
        strip.echo = a.echo.unwrap_or(strip.echo);
        strip.mute = a.mute.unwrap_or(strip.mute);
        strip.group = a.group.or(strip.group);
        let label = format!("Mixed {}", a.sound);
        self.arranged(after, label, None)
    }

    pub fn set_master(&mut self, a: SetMaster) -> Outcome {
        self.check_revision(a.revision)?;
        let mut after = self.project.clone();
        let m = &mut after.master;
        for (field, value) in [
            (&mut m.drums_db, a.drums_db),
            (&mut m.bass_db, a.bass_db),
            (&mut m.music_db, a.music_db),
            (&mut m.effects_db, a.effects_db),
            (&mut m.low_db, a.low_db),
            (&mut m.mid_db, a.mid_db),
            (&mut m.high_db, a.high_db),
            (&mut m.glue, a.glue),
        ] {
            *field = value.unwrap_or(*field);
        }
        self.arranged(after, "Adjusted the overall mix".into(), None)
    }

    pub fn automate(&mut self, a: SetRamp) -> Outcome {
        self.check_revision(a.revision)?;
        self.section(&a.section)?;
        if let Some(s) = &a.sound {
            if !self.project.tracks.iter().any(|t| &t.sound == s) {
                return Err(format!("'{s}' is not in the track yet"));
            }
        }
        let ramp = Ramp {
            section: a.section.clone(),
            what: a.what,
            from: a.from,
            to: a.to,
        };
        ramp.check()?;
        let rest = match a.what {
            Automate::Level => 0.0,
            Automate::Lowpass => 20_000.0,
            Automate::Highpass => 20.0,
        };
        let mut after = self.project.clone();
        for t in after
            .tracks
            .iter_mut()
            .filter(|t| a.sound.as_ref().is_none_or(|s| &t.sound == s))
        {
            t.ramps
                .retain(|r| !(r.what == a.what && r.section == a.section));
            if a.from != rest || a.to != rest {
                t.ramps.push(ramp.clone());
            }
        }
        let who = a.sound.as_deref().unwrap_or("everything");
        let label = format!(
            "{:?} of {who} goes {} to {} through {}",
            a.what, a.from, a.to, a.section
        );
        self.arranged(after, label, Some(a.section))
    }

    pub fn add_transition(&mut self, a: AddTransition) -> Outcome {
        self.check_revision(a.revision)?;
        let (first, length) = self.section(&a.into)?;
        let index = self
            .project
            .sections
            .iter()
            .position(|s| s.name == a.into)
            .ok_or("no such section")?;
        let previous = index
            .checked_sub(1)
            .map(|i| self.project.sections[i].clone());
        let needs_lead_in = matches!(
            a.kind,
            Transition::Riser | Transition::Roll | Transition::Reverse
        );
        if needs_lead_in && previous.is_none() {
            return Err(format!(
                "'{}' is at bar {first}, the very start, so nothing can lead into it",
                a.into
            ));
        }
        let lead = previous.as_ref().map_or(0, |p| p.bars);
        let (name, bars, note) = match a.kind {
            Transition::Riser => ("Riser", lead.min(4), "A4"),
            Transition::Fall => ("Fall", length.min(2), "A4"),
            Transition::Impact => ("Impact", 1, "A1"),
            Transition::Roll => ("Roll", lead.min(2), "D4"),
            Transition::Reverse => ("Reverse crash", 1, "A5"),
        };
        // One sound per length, since its sweep is timed to it.
        let usual = match a.kind {
            Transition::Riser => 4,
            Transition::Fall => 2,
            Transition::Roll => bars,
            Transition::Impact | Transition::Reverse => 1,
        };
        let name = if bars == usual {
            name.to_string()
        } else {
            format!("{name} {bars} bar")
        };
        check_name(&name)?;
        let mut after = self.project.clone();
        if after.sound(&name).is_err() {
            let seconds = bars as f32 * 240.0 / after.bpm;
            let mut sound = blank_sound(&name, note);
            sound.beats = match a.kind {
                Transition::Roll => 0.25,
                _ => (bars * 4) as f32,
            };
            sound.steps = vec![Step {
                say: format!("Ready-made {}", name.to_lowercase()),
                ops: transition_sound(a.kind, seconds),
            }];
            after.sounds.push(sound);
        }
        // Keep it honest: the sound must resolve before it is used.
        Patch::of(&after, &name, None)?;
        let whole = |bars: u32| vec![(0.0, (bars * 16) as f32, note.to_string(), 1.0)];
        let (section, from, to, every, notes) = match a.kind {
            Transition::Fall => (a.into.clone(), 1, bars, bars, whole(bars)),
            Transition::Impact => (a.into.clone(), 1, 1, 1, whole(1)),
            Transition::Riser | Transition::Reverse => {
                let p = previous.ok_or("no section before")?;
                (p.name, p.bars - bars + 1, p.bars, bars, whole(bars))
            }
            Transition::Roll => {
                let p = previous.ok_or("no section before")?;
                let mut steps = vec!["x.x.x.x.xxxxxxxx".to_string()];
                if bars == 2 {
                    steps.insert(0, "x...x...x.x.x.x.".to_string());
                }
                (
                    p.name,
                    p.bars - bars + 1,
                    p.bars,
                    bars,
                    from_steps(&steps, note)?,
                )
            }
        };
        place(
            &mut after,
            &name,
            section_part(&section, from, to, every, notes),
        );
        let label = format!("Added a {} into {}", name.to_lowercase(), a.into);
        let listen = if needs_lead_in { section } else { a.into };
        self.arranged(after, label, Some(listen))
    }
}
