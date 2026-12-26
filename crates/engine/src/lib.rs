//! Turns a project into audio. The same input always gives the same output.

pub mod patch;
pub mod voice;

use dsp::osc::Tables;
use dsp::{db_to_gain, effects, peak, Stereo};
use patch::Patch;
use project::{note_number, Project, Track};
use std::collections::HashMap;

pub const SAMPLE_RATE: u32 = 48_000;

/// The wave tables take a moment to build, so build them once.
fn tables() -> &'static Tables {
    static TABLES: std::sync::OnceLock<Tables> = std::sync::OnceLock::new();
    TABLES.get_or_init(Tables::default)
}
/// Highest sample value in anything written out (-1 dB).
pub const CEILING: f32 = 0.891;

struct Note {
    start: usize,
    pitch: f32,
    seconds: f32,
    velocity: f32,
}

fn notes_of(track: &Track, bpm: f32, bars: u32) -> Result<Vec<Note>, String> {
    let step_s = 60.0 / bpm / 4.0;
    let mut notes = Vec::new();
    for part in &track.parts {
        let mut bar = part.from;
        while bar <= part.to.min(bars) {
            for (at, len, name, velocity) in &part.notes {
                let step = (bar - 1) as f32 * 16.0 + at;
                if step >= (part.to.min(bars) * 16) as f32 {
                    continue;
                }
                notes.push(Note {
                    start: (step * step_s * SAMPLE_RATE as f32) as usize,
                    pitch: note_number(name)?,
                    seconds: len * step_s,
                    velocity: *velocity,
                });
            }
            bar += part.every;
        }
    }
    notes.sort_by_key(|n| n.start);
    Ok(notes)
}

fn mix_into(target: &mut Stereo, source: &[[f32; 2]], at: usize, gain: [f32; 2]) {
    if target.len() < at + source.len() {
        target.resize(at + source.len(), [0.0; 2]);
    }
    for (t, s) in target[at..].iter_mut().zip(source) {
        t[0] += s[0] * gain[0];
        t[1] += s[1] * gain[1];
    }
}

/// One sound played by `notes`, with its chop, pump, echo and room.
fn play(patch: &Patch, tables: &Tables, notes: &[Note], bpm: f32, kicks: &[usize]) -> Stereo {
    let beat = 60.0 / bpm * SAMPLE_RATE as f32;
    let mut cache: HashMap<(u32, u32, u32), Stereo> = HashMap::new();
    let mut bus = Stereo::new();
    for n in notes {
        let key = (n.pitch.to_bits(), n.seconds.to_bits(), n.velocity.to_bits());
        let audio = cache.entry(key).or_insert_with(|| {
            voice::render(patch, tables, n.pitch, n.seconds, n.velocity, SAMPLE_RATE)
        });
        mix_into(&mut bus, audio, n.start, [1.0, 1.0]);
    }
    if let Some((pattern, depth, soft)) = &patch.chop {
        let smooth = soft / 1000.0 * SAMPLE_RATE as f32;
        effects::gate(&mut bus, pattern, beat / 4.0, *depth, smooth);
    }
    if let Some((beats, feedback, mix)) = patch.echo {
        effects::ping_pong(&mut bus, (beats * beat) as usize, feedback, mix);
    }
    if let Some((size, mix)) = patch.room {
        effects::reverb(&mut bus, size, mix, SAMPLE_RATE as f32);
    }
    if patch.pump > 0.0 {
        effects::pump(&mut bus, kicks, patch.pump, beat * 0.75);
    }
    bus
}

fn normalise(audio: &mut Stereo, to: f32) {
    let p = peak(audio);
    if p > 0.0 {
        let g = to / p;
        audio.iter_mut().for_each(|s| *s = [s[0] * g, s[1] * g]);
    }
}

/// One note of a sound on its own, after `steps` of its own steps (all if `None`).
pub fn audition(project: &Project, name: &str, steps: Option<usize>) -> Result<Stereo, String> {
    let sound = project.sound(name)?;
    let patch = Patch::of(project, name, steps)?;
    let tables = tables();
    let beat_s = 60.0 / project.bpm;
    // Twice over, so rhythms and echoes can be heard.
    let notes: Vec<Note> = (0..2)
        .map(|i| {
            let gap = (sound.beats.ceil() + 1.0) * beat_s;
            Ok(Note {
                start: (i as f32 * gap * SAMPLE_RATE as f32) as usize,
                pitch: note_number(&sound.note)?,
                seconds: sound.beats * beat_s,
                velocity: 1.0,
            })
        })
        .collect::<Result<_, String>>()?;
    // A stand-in kick on every beat, so ducking can be heard on its own.
    let beat = 60.0 / project.bpm * SAMPLE_RATE as f32;
    let length = ((sound.beats.ceil() + 1.0) * 2.0) as usize;
    let kicks: Vec<usize> = (0..length).map(|i| (i as f32 * beat) as usize).collect();
    let mut audio = play(&patch, tables, &notes, project.bpm, &kicks);
    normalise(&mut audio, 0.7);
    Ok(audio)
}

/// One note with all its effects and no level adjustment, for measuring.
pub fn single(project: &Project, name: &str) -> Result<Stereo, String> {
    let sound = project.sound(name)?;
    let patch = Patch::of(project, name, None)?;
    let beat = 60.0 / project.bpm * SAMPLE_RATE as f32;
    let note = Note {
        start: 0,
        pitch: note_number(&sound.note)?,
        seconds: sound.beats * 60.0 / project.bpm,
        velocity: 1.0,
    };
    let kicks: Vec<usize> = (0..=sound.beats.ceil() as usize)
        .map(|i| (i as f32 * beat) as usize)
        .collect();
    Ok(play(&patch, tables(), &[note], project.bpm, &kicks))
}

pub struct Mix {
    pub audio: Stereo,
    /// Each track on its own, at its level in the mix, before the limiter.
    pub tracks: Vec<(String, Stereo)>,
}

/// The whole loop. `kick` names the track whose hits drive the pump.
pub fn render(project: &Project, kick: &str) -> Result<Mix, String> {
    let tables = tables();
    let kicks: Vec<usize> = match project.tracks.iter().find(|t| t.sound == kick) {
        Some(t) => notes_of(t, project.bpm, project.bars)?
            .iter()
            .map(|n| n.start)
            .collect(),
        None => Vec::new(),
    };
    let mut audio = Stereo::new();
    let mut tracks = Vec::new();
    for track in &project.tracks {
        let patch = Patch::of(project, &track.sound, None)?;
        let notes = notes_of(track, project.bpm, project.bars)?;
        let mut bus = play(&patch, tables, &notes, project.bpm, &kicks);
        normalise(&mut bus, db_to_gain(track.level_db));
        let gain = [1.0 - track.pan.max(0.0), 1.0 + track.pan.min(0.0)];
        bus.iter_mut()
            .for_each(|s| *s = [s[0] * gain[0], s[1] * gain[1]]);
        mix_into(&mut audio, &bus, 0, [1.0, 1.0]);
        tracks.push((track.sound.clone(), bus));
    }
    master(&mut audio);
    Ok(Mix { audio, tracks })
}

/// Remove rumble, push into a soft clipper, then limit.
fn master(audio: &mut Stereo) {
    use dsp::filter::{Kind, Svf};
    let sr = SAMPLE_RATE as f32;
    for c in 0..2 {
        let mut rumble = Svf::default();
        rumble.set(28.0, 0.0, sr);
        audio
            .iter_mut()
            .for_each(|s| s[c] = rumble.process(Kind::High, s[c]));
    }
    normalise(audio, 1.8);
    audio
        .iter_mut()
        .for_each(|s| *s = s.map(|v| (v * 0.8).tanh() / 0.8));
    effects::limit(audio, CEILING, sr);
}
