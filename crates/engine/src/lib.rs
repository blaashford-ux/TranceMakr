//! Turns a project into audio. The same input always gives the same output.

pub mod patch;
pub mod voice;

use dsp::osc::Tables;
use dsp::{channel, db_to_gain, effects, meter, peak, Stereo};
use patch::Patch;
use project::{note_number, Automate, Group, Master, Project, Strip, Track};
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

/// The notes of a track that sound between two points (in samples), with
/// their starts measured from `from`.
fn notes_of(project: &Project, track: &Track, from: usize, to: usize) -> Result<Vec<Note>, String> {
    let step_s = 60.0 / project.bpm / 4.0;
    let step = step_s * SAMPLE_RATE as f32;
    let mut notes = Vec::new();
    for part in &track.parts {
        let Some((first, last)) = project.part_bars(part) else {
            continue;
        };
        let end = (last * 16) as f32;
        let mut bar = first;
        while bar <= last {
            for (at, len, name, velocity) in &part.notes {
                let at = (bar - 1) as f32 * 16.0 + at;
                let start = (at * step) as usize;
                let finish = ((at + len) * step) as usize;
                if at >= end || start >= to || finish <= from {
                    continue;
                }
                notes.push(Note {
                    start: start.saturating_sub(from),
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

/// How loud a track's pattern is on its own, so its level means the same
/// however much of the track is being played.
fn reference_peak(project: &Project, track: &Track, patch: &Patch) -> Result<f32, String> {
    let step_s = 60.0 / project.bpm / 4.0;
    let mut loudest = 0.0f32;
    let mut seen: Vec<&[(f32, f32, String, f32)]> = Vec::new();
    for part in &track.parts {
        if seen.contains(&part.notes.as_slice()) {
            continue;
        }
        seen.push(&part.notes);
        let notes = part
            .notes
            .iter()
            .map(|(at, len, name, velocity)| {
                Ok(Note {
                    start: (at * step_s * SAMPLE_RATE as f32) as usize,
                    pitch: note_number(name)?,
                    seconds: len * step_s,
                    velocity: *velocity,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        loudest = loudest.max(peak(&play(patch, tables(), &notes, project.bpm, &[])));
    }
    Ok(loudest)
}

/// Apply the track's changes over time. `from` is where the audio starts.
fn automate(project: &Project, track: &Track, bus: &mut Stereo, from: usize) {
    use dsp::filter::{Kind, Svf};
    const BLOCK: usize = 64;
    let bar = 240.0 / project.bpm * SAMPLE_RATE as f32;
    for what in [Automate::Level, Automate::Lowpass, Automate::Highpass] {
        // (start, end, from, to) in samples of the whole track, in order.
        let mut ramps: Vec<(f32, f32, f32, f32)> = track
            .ramps
            .iter()
            .filter(|r| r.what == what)
            .filter_map(|r| {
                let (first, length) = project.span(&r.section)?;
                let start = (first - 1) as f32 * bar;
                Some((start, start + length as f32 * bar, r.from, r.to))
            })
            .collect();
        if ramps.is_empty() {
            continue;
        }
        ramps.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Outside a ramp the control is at rest.
        let rest = match what {
            Automate::Level => 0.0,
            Automate::Lowpass => 20_000.0,
            Automate::Highpass => 20.0,
        };
        let value = |i: usize| {
            let t = (from + i) as f32;
            ramps
                .iter()
                .find(|r| t >= r.0 && t < r.1)
                .map_or(rest, |&(start, end, a, b)| {
                    let x = (t - start) / (end - start);
                    if what == Automate::Level {
                        a + (b - a) * x
                    } else {
                        a * (b / a).powf(x)
                    }
                })
        };
        match what {
            Automate::Level => {
                let mut gain = db_to_gain(value(0));
                for (i, s) in bus.iter_mut().enumerate() {
                    // Eased, so the edge of a ramp cannot click.
                    gain += (db_to_gain(value(i)) - gain) * 0.01;
                    *s = [s[0] * gain, s[1] * gain];
                }
            }
            _ => {
                let kind = if what == Automate::Lowpass {
                    Kind::Low
                } else {
                    Kind::High
                };
                let mut filters = [Svf::default(); 2];
                let mut cutoff = value(0);
                for (i, s) in bus.iter_mut().enumerate() {
                    if i % BLOCK == 0 {
                        cutoff += (value(i) - cutoff) * 0.3;
                        filters
                            .iter_mut()
                            .for_each(|f| f.set(cutoff, 0.1, SAMPLE_RATE as f32));
                    }
                    for c in 0..2 {
                        s[c] = filters[c].process(kind, s[c]);
                    }
                }
            }
        }
    }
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
    if let Some((size, mix)) = patch.shimmer {
        effects::shimmer(&mut bus, size, mix, SAMPLE_RATE as f32);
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
    /// Each track on its own, if asked for, before the limiter.
    pub tracks: Vec<(String, Stereo)>,
}

#[derive(Default)]
pub struct Options {
    /// First and last bar to render; the whole track if `None`.
    pub bars: Option<(u32, u32)>,
    pub keep_tracks: bool,
    /// Master to this loudness, as for release.
    pub finish: Option<Target>,
}

/// Bars rendered before the part asked for, so echoes and tails are in place.
const RUN_UP: u32 = 4;

/// Any sound with "kick" in its name makes the others duck.
fn is_kick(sound: &str) -> bool {
    sound.to_lowercase().contains("kick")
}

/// The whole track, or a stretch of it.
pub fn render(project: &Project, options: &Options) -> Result<Mix, String> {
    let bar = 240.0 / project.bpm * SAMPLE_RATE as f32;
    let total = project.total_bars();
    let (first, last) = options.bars.unwrap_or((1, total));
    let (first, last) = (first.clamp(1, total), last.clamp(1, total));
    let from = (first.saturating_sub(RUN_UP + 1) as f32 * bar) as usize;
    let to = (last.max(first) as f32 * bar) as usize;
    let skip = ((first - 1) as f32 * bar) as usize - from;

    let mut kicks = Vec::new();
    for track in project.tracks.iter().filter(|t| is_kick(&t.sound)) {
        kicks.extend(notes_of(project, track, from, to)?.iter().map(|n| n.start));
    }
    kicks.sort_unstable();

    let one = |track: &Track| -> Result<Stereo, String> {
        let patch = Patch::of(project, &track.sound, None)?;
        let notes = notes_of(project, track, from, to)?;
        if notes.is_empty() {
            return Ok(Stereo::new());
        }
        let reference = reference_peak(project, track, &patch)?.max(1e-6);
        let mut bus = play(&patch, tables(), &notes, project.bpm, &kicks);
        // From here the pattern's loudest point is 1.
        bus.iter_mut()
            .for_each(|s| *s = [s[0] / reference, s[1] / reference]);
        strip(&track.strip, &mut bus);
        automate(project, track, &mut bus, from);
        let group = track.strip.group.unwrap_or_else(|| Group::of(&track.sound));
        let level = db_to_gain(track.level_db + project.master.group_db(group));
        let gain = [
            level * (1.0 - track.pan.max(0.0)),
            level * (1.0 + track.pan.min(0.0)),
        ];
        bus.iter_mut()
            .for_each(|s| *s = [s[0] * gain[0], s[1] * gain[1]]);
        Ok(bus)
    };

    let mut audio = vec![[0.0; 2]; to - from];
    let mut tracks = Vec::new();
    // What each track sends to the shared room and echo.
    let mut sends = [vec![[0.0f32; 2]; to - from], vec![[0.0f32; 2]; to - from]];
    let playing: Vec<&Track> = project.tracks.iter().filter(|t| !t.strip.mute).collect();
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    // A few tracks at a time, mixed in order so the result is repeatable.
    for group in playing.chunks(workers) {
        let buses: Vec<Result<Stereo, String>> = std::thread::scope(|scope| {
            let running: Vec<_> = group.iter().map(|t| scope.spawn(|| one(t))).collect();
            running
                .into_iter()
                .map(|h| h.join().unwrap_or_else(|_| Err("rendering failed".into())))
                .collect()
        });
        for (track, bus) in group.iter().zip(buses) {
            let bus = bus?;
            mix_into(&mut audio, &bus, 0, [1.0, 1.0]);
            let strip = &track.strip;
            for (send, amount) in sends.iter_mut().zip([strip.reverb, strip.echo]) {
                if amount > 0.0 {
                    mix_into(send, &bus, 0, [amount, amount]);
                }
            }
            if options.keep_tracks {
                tracks.push((track.sound.clone(), bus));
            }
        }
    }
    let echo_samples = (45.0 / project.bpm * SAMPLE_RATE as f32) as usize; // dotted eighth
    let [room, echo] = sends;
    add_wet(&mut audio, room, |a| {
        effects::reverb(a, 0.6, 0.9, SAMPLE_RATE as f32)
    });
    add_wet(&mut audio, echo, |a| {
        effects::ping_pong(a, echo_samples, 0.4, 0.9)
    });
    audio.drain(..skip.min(audio.len()));
    master_chain(&project.master, &mut audio);
    match options.finish {
        None => finalise(&mut audio, MASTER_GAIN, CEILING),
        Some(target) => finish(&mut audio, target),
    }
    Ok(Mix { audio, tracks })
}

fn strip(strip: &Strip, bus: &mut Stereo) {
    let sr = SAMPLE_RATE as f32;
    channel::tone(bus, strip.low_db, strip.mid_db, strip.high_db, sr);
    if strip.punch > 0.0 {
        let p = strip.punch;
        channel::compress(bus, -6.0 - 14.0 * p, 1.0 + 3.0 * p, 4.0 * p, sr);
    }
}

/// Mix in only what `effect` adds to what was sent to it.
fn add_wet(mix: &mut Stereo, send: Stereo, effect: impl FnOnce(&mut Stereo)) {
    if send.iter().all(|s| *s == [0.0; 2]) {
        return;
    }
    let mut wet = send.clone();
    effect(&mut wet);
    for ((m, w), dry) in mix.iter_mut().zip(wet).zip(send) {
        m[0] += w[0] - dry[0];
        m[1] += w[1] - dry[1];
    }
}

/// Everything on the master bus before loudness.
fn master_chain(master: &Master, audio: &mut Stereo) {
    use dsp::filter::{Kind, Svf};
    let sr = SAMPLE_RATE as f32;
    for c in 0..2 {
        let mut rumble = Svf::default();
        rumble.set(28.0, 0.0, sr);
        audio
            .iter_mut()
            .for_each(|s| s[c] = rumble.process(Kind::High, s[c]));
    }
    channel::tone(audio, master.low_db, master.mid_db, master.high_db, sr);
    if master.glue > 0.0 {
        let g = master.glue;
        channel::compress(audio, -10.0, 1.0 + 1.5 * g, 2.0 * g, sr);
    }
    channel::centre_bass(audio, 120.0, sr);
}

/// Fixed for listening while working, so a quiet section stays quieter than a
/// full one.
const MASTER_GAIN: f32 = 1.577;

/// Push into a soft clipper, then limit true peaks.
fn finalise(audio: &mut Stereo, gain: f32, ceiling: f32) {
    audio
        .iter_mut()
        .for_each(|s| *s = s.map(|v| (v * gain * 0.8).tanh() / 0.8));
    effects::limit(audio, ceiling, SAMPLE_RATE as f32);
}

/// How loud the finished file should be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub lufs: f32,
    /// Highest true peak, in dBTP.
    pub peak_db: f32,
}

impl Target {
    pub const CLUB: Target = Target {
        lufs: -8.0,
        peak_db: -1.0,
    };
    pub const STREAMING: Target = Target {
        lufs: -10.0,
        peak_db: -2.0,
    };
}

/// Find the drive that lands on the target loudness.
fn finish(audio: &mut Stereo, target: Target) {
    // A hair under, so measurement differences cannot take it over.
    let ceiling = db_to_gain(target.peak_db - 0.15);
    let source = std::mem::take(audio);
    let mut gain_db = (target.lufs - meter::lufs(&source)).clamp(-24.0, 30.0);
    for _ in 0..5 {
        *audio = source.clone();
        finalise(audio, db_to_gain(gain_db), ceiling);
        let short = target.lufs - meter::lufs(audio);
        if short.abs() < 0.2 || gain_db >= 30.0 {
            break;
        }
        // Limiting eats some of each boost, so push a little further.
        gain_db = (gain_db + short * 1.3).min(30.0);
    }
}
