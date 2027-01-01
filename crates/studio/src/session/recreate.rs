//! Working from an existing track: reading it, and matching sounds in it.

use super::finish::read_audio;
use super::{blank_sound, check_name, Outcome, Session, Variation};
use analysis::track::Reading;
use engine::SAMPLE_RATE;
use project::{FilterKind, Op, Part, Project, Section, Step, Track, Wave};
use rustfft::{num_complex::Complex, FftPlanner};
use schemars::JsonSchema;
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize, JsonSchema)]
pub struct Reference {
    /// Name of a WAV, FLAC or MP3 file in the "references" folder.
    pub reference: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct BuildFrom {
    pub reference: String,
    pub revision: u64,
}

#[derive(Deserialize, JsonSchema)]
pub struct Clip {
    pub reference: String,
    /// Seconds into the file where the sound starts.
    pub start: f32,
    /// How long it lasts, 0.05 to 4 seconds.
    pub length: f32,
}

#[derive(Deserialize, JsonSchema)]
pub struct MatchSound {
    pub reference: String,
    pub start: f32,
    pub length: f32,
    /// Name for the new sound.
    pub name: String,
    pub revision: u64,
}

impl Session {
    fn reference(&self, name: &str) -> Result<Vec<[f32; 2]>, String> {
        // Only a plain file name, never a path elsewhere.
        if Path::new(name).file_name().and_then(|n| n.to_str()) != Some(name) {
            return Err("give just the file's name, from the references folder".into());
        }
        read_audio(&self.dir.join("references").join(name))
    }

    fn clip(&self, name: &str, start: f32, length: f32) -> Result<Vec<[f32; 2]>, String> {
        if !(start >= 0.0 && (0.05..=4.0).contains(&length)) {
            return Err("start is 0 or more seconds, length 0.05 to 4 seconds".into());
        }
        let audio = self.reference(name)?;
        let from = (start * SAMPLE_RATE as f32) as usize;
        let to = from + (length * SAMPLE_RATE as f32) as usize;
        if from >= audio.len() {
            return Err(format!(
                "that file is only {:.0} seconds long",
                audio.len() as f32 / SAMPLE_RATE as f32
            ));
        }
        Ok(audio[from..to.min(audio.len())].to_vec())
    }

    fn reading(&self, name: &str) -> Result<Reading, String> {
        analysis::track::read(&self.reference(name)?, SAMPLE_RATE)
    }

    pub fn hear_reference(&mut self, a: Clip) -> Outcome {
        let clip = self.clip(&a.reference, a.start, a.length)?;
        self.output.play(clip, false);
        Ok(format!(
            "Playing {:.1} seconds from {:.1} seconds in.",
            a.length, a.start
        )
        .into())
    }

    pub fn analyse_track(&mut self, a: Reference) -> Outcome {
        let reading = self.reading(&a.reference)?;
        serde_json::to_string(&reading)
            .map(Into::into)
            .map_err(|e| e.to_string())
    }

    /// Lay the project out like a reference, with a starting kick and bass.
    pub fn build_from_track(&mut self, a: BuildFrom) -> Outcome {
        self.check_revision(a.revision)?;
        let r = self.reading(&a.reference)?;
        let mut after = self.project.clone();
        after.bpm = r.tempo;
        after.key = r.key.clone();
        after.sections = r
            .sections
            .iter()
            .map(|s| Section {
                name: s.name.clone(),
                bars: s.bars,
                energy: s.energy,
            })
            .collect();
        // The old arrangement belonged to the old sections.
        after.tracks.clear();
        for name in ["Kick", "Bass"] {
            if after.sound(name).is_err() {
                after.sounds.push(starter(name));
            }
        }
        let lane = |sound: &str, level_db: f32, parts: Vec<Part>| Track {
            sound: sound.into(),
            level_db,
            pan: 0.0,
            strip: Default::default(),
            parts,
            ramps: Vec::new(),
        };
        let hits = |pattern: &str| -> Vec<usize> {
            pattern
                .char_indices()
                .filter(|(_, c)| *c == 'x')
                .map(|(i, _)| i)
                .collect()
        };
        let part = |section: &str, every: u32, notes| Part {
            section: Some(section.into()),
            from: 1,
            to: 0,
            every,
            notes,
        };
        let kick: Vec<_> = hits(&r.kick)
            .into_iter()
            .map(|s| (s as f32, 1.0, "A1".to_string(), 1.0))
            .collect();
        let bass: Vec<_> = r
            .bass_notes
            .iter()
            .enumerate()
            .flat_map(|(bar, note)| {
                hits(&r.bass)
                    .into_iter()
                    .map(move |s| ((bar * 16 + s) as f32, 1.0, note.clone(), 0.9))
            })
            .collect();
        for (sound, level, every, notes) in [("Kick", -3.0, 1, kick), ("Bass", -8.0, 4, bass)] {
            let parts: Vec<Part> = r
                .sections
                .iter()
                .filter(|s| s.has_kick && !notes.is_empty())
                .map(|s| part(&s.name, every, notes.clone()))
                .collect();
            if !parts.is_empty() {
                after.tracks.push(lane(sound, level, parts));
            }
        }
        let label = format!("Laid out like {}", a.reference);
        self.commit(after, label.clone(), label.clone(), None)?;
        let names: Vec<String> = r
            .sections
            .iter()
            .map(|s| format!("{} {}", s.name, s.bars))
            .collect();
        Ok(format!(
            "{label}: {:.0} BPM, {}, sections {}. Kick {} and bass {} are a starting \
             point from what could be heard; check them by ear. Revision {}.",
            r.tempo,
            r.key,
            names.join(", "),
            r.kick,
            r.bass,
            self.revision
        )
        .into())
    }

    /// Make a new sound as close as possible to a short stretch of a track.
    pub fn match_sound(&mut self, a: MatchSound) -> Outcome {
        self.check_revision(a.revision)?;
        check_name(&a.name)?;
        if self.project.sound(&a.name).is_ok() {
            return Err(format!("there is already a sound called '{}'", a.name));
        }
        let clip = self.clip(&a.reference, a.start, a.length)?;
        let found = search(&clip)?;
        let build = |c: &Candidate| {
            let mut project = self.project.clone();
            let mut sound = blank_sound(&a.name, &c.note);
            sound.beats = (c.held * project.bpm / 60.0).clamp(0.05, 64.0);
            sound.steps.push(Step {
                say: format!("Matched to {} at {:.1} s", a.reference, a.start),
                ops: c.ops.clone(),
            });
            project.sounds.push(sound);
            project
        };
        let projects: Vec<(String, Project)> = found
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let closeness = if i == 0 { "closest" } else { "also close" };
                let label = format!("{closeness}, {:.1} dB apart", c.distance);
                (label, build(c))
            })
            .collect();
        let best = projects.first().ok_or("nothing came close")?.1.clone();
        let label = format!("Matched {} from {}", a.name, a.reference);
        self.commit(best, label.clone(), label.clone(), Some(a.name.clone()))?;
        let mut text = format!("{label}.");
        for (i, (l, _)) in projects.iter().enumerate() {
            text += &format!(" {}: {l}.", i + 1);
        }
        self.variations = projects
            .into_iter()
            .map(|(label, project)| Variation {
                label,
                sound: a.name.clone(),
                project,
            })
            .collect();
        self.play_sound(&a.name)?;
        Ok(format!(
            "{text} The closest is in use and playing; choose_variation picks another. \
             Under 6 dB apart is a good match, over 12 is only a rough likeness. \
             Revision {}.",
            self.revision
        )
        .into())
    }
}

/// Plain kick and bass sounds to start from.
fn starter(name: &str) -> project::Sound {
    let mut sound = blank_sound(name, "A1");
    sound.beats = 0.5;
    let ops = if name == "Kick" {
        vec![
            Op::Pitch {
                from: 36.0,
                to: 0.0,
                time: 0.09,
            },
            Op::Shape {
                attack: 0.001,
                decay: 0.28,
                sustain: 0.0,
                release: 0.05,
            },
            Op::Drive { amount: 0.4 },
        ]
    } else {
        vec![
            Op::Wave { wave: Wave::Saw },
            Op::Filter {
                kind: FilterKind::Low,
                from: 1200.0,
                to: 250.0,
                time: 0.1,
                resonance: 0.2,
            },
            Op::Shape {
                attack: 0.003,
                decay: 0.15,
                sustain: 0.4,
                release: 0.03,
            },
        ]
    };
    sound.steps.push(Step {
        say: format!("A starting {}", name.to_lowercase()),
        ops,
    });
    sound
}

const FRAMES: usize = 24;
const BANDS: usize = 32;
const FFT: usize = 2048;

/// Loudness in each band at each of a fixed number of moments, in dB.
struct Print(Vec<[f32; BANDS]>);

fn print_of(audio: &[[f32; 2]], length: usize) -> Print {
    let fft = FftPlanner::new().plan_fft_forward(FFT);
    let power: f32 = audio
        .iter()
        .take(length)
        .map(|s| (0.5 * (s[0] + s[1])).powi(2))
        .sum::<f32>()
        / length.max(1) as f32;
    // Compare at the same overall level.
    let scale = 1.0 / power.sqrt().max(1e-6);
    let bin = SAMPLE_RATE as f32 / FFT as f32;
    let edge = |k: usize| (30.0 * 500f32.powf(k as f32 / BANDS as f32) / bin) as usize;
    Print(
        (0..FRAMES)
            .map(|f| {
                let from = f * length.saturating_sub(FFT / 2) / FRAMES;
                let mut buf: Vec<Complex<f32>> = (0..FFT)
                    .map(|i| {
                        let v = audio.get(from + i).map_or(0.0, |s| 0.5 * (s[0] + s[1]));
                        let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / FFT as f32).cos();
                        Complex::new(v * w * scale, 0.0)
                    })
                    .collect();
                fft.process(&mut buf);
                std::array::from_fn(|k| {
                    let lo = edge(k);
                    let hi = edge(k + 1).max(lo + 1).min(FFT / 2);
                    let p: f32 = buf[lo..hi].iter().map(|c| c.norm_sqr()).sum();
                    10.0 * (p / (FFT * FFT) as f32).max(1e-12).log10()
                })
            })
            .collect(),
    )
}

/// Average difference in dB, counting only what is loud enough to matter.
fn distance(target: &Print, other: &Print) -> f32 {
    let top = target.0.iter().flatten().fold(f32::MIN, |m, &v| m.max(v));
    let floor = top - 45.0;
    let mut sum = 0.0;
    let mut weight = 0.0;
    for (a, b) in target.0.iter().zip(&other.0) {
        for (&x, &y) in a.iter().zip(b) {
            let (x, y) = (x.max(floor), y.max(floor));
            // Loud parts of either matter more than near-silence.
            let w = 0.15 + ((x.max(y) - floor) / 45.0);
            sum += (x - y).abs() * w;
            weight += w;
        }
    }
    sum / weight.max(1e-9)
}

/// The note heard, as a MIDI number, from how the wave repeats.
fn pitch_of(mono: &[f32]) -> f32 {
    let sr = SAMPLE_RATE as f32;
    // Skip the click and any sweep at the start if there is enough after it.
    let skip = (mono.len() / 4).min((sr * 0.08) as usize);
    let part = &mono[skip..mono.len().min(skip + 16_384)];
    let (low, high) = ((sr / 1500.0) as usize, (sr / 32.0) as usize);
    let high = high.min(part.len() / 2);
    let scores: Vec<f32> = (low..high.max(low + 1))
        .map(|lag| {
            let (mut top, mut a, mut b) = (0.0f32, 0.0f32, 0.0f32);
            for i in 0..part.len() - lag {
                top += part[i] * part[i + lag];
                a += part[i] * part[i];
                b += part[i + lag] * part[i + lag];
            }
            top / (a * b).sqrt().max(1e-9)
        })
        .collect();
    let best = scores.iter().copied().fold(0.0, f32::max);
    if best < 0.2 {
        return 57.0; // no clear note
    }
    let mut i = scores.iter().position(|&v| v > best * 0.9).unwrap_or(0);
    while i + 1 < scores.len() && scores[i + 1] > scores[i] {
        i += 1;
    }
    69.0 + 12.0 * (sr / (i + low) as f32 / 440.0).log2()
}

const GENES: usize = 22;
type Genes = [f32; GENES];

#[derive(Clone)]
struct Candidate {
    ops: Vec<Op>,
    note: String,
    held: f32,
    distance: f32,
}

/// Turn numbers between 0 and 1 into a sound.
fn decode(g: &Genes, midi: f32, length: f32) -> (Vec<Op>, String, f32) {
    let pick = |v: f32, n: usize| ((v * n as f32) as usize).min(n - 1);
    // Below `off` the control is not used at all.
    let some = |v: f32, off: f32, top: f32| ((v - off) / (1.0 - off)).max(0.0) * top;
    let log = |v: f32, lo: f32, hi: f32| lo * (hi / lo).powf(v);
    let wave = [Wave::Sine, Wave::Saw, Wave::Square][pick(g[0], 3)];
    let from = log(g[14], 80.0, 20_000.0).min(20_000.0);
    let to = log(g[15], 80.0, 20_000.0).min(20_000.0);
    let ratios = [0.5, 1.0, 1.414, 2.0, 3.0, 3.5, 5.0, 7.0];
    let ops = vec![
        Op::Wave { wave },
        Op::Copies {
            count: 1 + pick((g[1] - 0.4).max(0.0) / 0.6, 7) as u32,
            cents: g[2] * 35.0,
            width: 0.6,
        },
        Op::Sub {
            level: some(g[3], 0.5, 1.5),
        },
        Op::Fm {
            ratio: ratios[pick(g[5], ratios.len())],
            amount: some(g[4], 0.35, 1.0).powi(2) * 14.0,
            feedback: some(g[6], 0.6, 3.0),
            decay: 0.0,
        },
        Op::Pitch {
            from: some(g[7], 0.4, 40.0),
            to: 0.0,
            time: log(g[8], 0.005, 0.4),
        },
        Op::Shape {
            attack: g[9].powi(3) * length,
            decay: 0.01 + g[10].powi(2) * 2.0,
            sustain: g[11],
            release: log(g[12], 0.005, 1.0),
        },
        Op::Drive {
            amount: some(g[13], 0.5, 2.0),
        },
        Op::Filter {
            kind: FilterKind::Low,
            from,
            to,
            time: g[16] * g[16] * 1.5,
            resonance: g[17] * 0.8,
        },
        Op::LowCut {
            hz: if g[18] < 0.6 {
                0.0
            } else {
                log((g[18] - 0.6) / 0.4, 60.0, 6000.0)
            },
        },
        Op::Room {
            size: 0.5,
            mix: some(g[20], 0.7, 0.5),
        },
    ];
    let octave = [-12.0, 0.0, 12.0][pick((g[19] - 0.5) * 2.0 + 0.5, 3)];
    let midi = (midi + octave).round().clamp(12.0, 108.0) as i32;
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let note = format!("{}{}", NAMES[(midi % 12) as usize], midi / 12 - 1);
    let held = length * (0.15 + 0.85 * g[21]);
    (ops, note, held)
}

/// Render a candidate and see how far it is from the target.
fn score(g: &Genes, midi: f32, length: usize, target: &Print) -> Candidate {
    let seconds = length as f32 / SAMPLE_RATE as f32;
    let (ops, note, held) = decode(g, midi, seconds);
    let mut sound = blank_sound("m", &note);
    sound.beats = held * 2.0;
    sound.steps.push(Step {
        say: String::new(),
        ops: ops.clone(),
    });
    let project = Project {
        version: 1,
        name: "m".into(),
        bpm: 120.0,
        key: "A minor".into(),
        bars: 1,
        sections: Vec::new(),
        sounds: vec![sound],
        master: Default::default(),
        tracks: Vec::new(),
    };
    let distance = engine::single(&project, "m")
        .map(|audio| distance(target, &print_of(&audio, length)))
        .unwrap_or(f32::MAX);
    Candidate {
        ops,
        note,
        held,
        distance,
    }
}

struct Random(u64);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Try many settings, then keep refining the best ones.
fn search(clip: &[[f32; 2]]) -> Result<Vec<Candidate>, String> {
    const ISLANDS: u64 = 4;
    const SCATTER: usize = 180;
    const REFINE: usize = 400;
    // Start where the sound does.
    let peak = clip.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
    if peak < 0.001 {
        return Err("that stretch is silent".into());
    }
    let begin = clip
        .iter()
        .position(|s| s[0].abs().max(s[1].abs()) > peak * 0.05)
        .unwrap_or(0);
    let clip = &clip[begin..];
    let length = clip.len().max(FFT);
    let target = print_of(clip, length);
    let mono: Vec<f32> = clip.iter().map(|s| 0.5 * (s[0] + s[1])).collect();
    let midi = if mono.len() > 4096 {
        pitch_of(&mono)
    } else {
        57.0
    };

    let island = |n: u64| {
        let mut random =
            Random(0x9E37_79B9_7F4A_7C15 ^ (n + 1).wrapping_mul(0x2545_F491_4F6C_DD1D));
        let mut best: Option<(Genes, Candidate)> = None;
        let mut keep = |g: Genes, c: Candidate| {
            if best.as_ref().is_none_or(|b| c.distance < b.1.distance) {
                best = Some((g, c));
            }
            best.as_ref().map(|b| b.0)
        };
        let mut current = [0.5; GENES];
        for _ in 0..SCATTER {
            let g: Genes = std::array::from_fn(|_| random.next());
            current = keep(g, score(&g, midi, length, &target)).unwrap_or(g);
        }
        for i in 0..REFINE {
            // Smaller nudges as the search closes in.
            let reach = 0.35 * (1.0 - i as f32 / REFINE as f32) + 0.03;
            let mut g = current;
            for _ in 0..1 + (random.next() * 3.0) as usize {
                let k = (random.next() * GENES as f32) as usize % GENES;
                g[k] = (g[k] + (random.next() - 0.5) * 2.0 * reach).clamp(0.0, 1.0);
            }
            current = keep(g, score(&g, midi, length, &target)).unwrap_or(current);
        }
        best.map(|b| b.1)
    };
    let mut found: Vec<Candidate> = std::thread::scope(|scope| {
        let running: Vec<_> = (0..ISLANDS)
            .map(|n| scope.spawn(move || island(n)))
            .collect();
        running
            .into_iter()
            .filter_map(|h| h.join().ok().flatten())
            .collect()
    });
    found.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    found.truncate(3);
    Ok(found)
}
