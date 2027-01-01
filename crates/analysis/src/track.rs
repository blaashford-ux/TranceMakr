//! Reading a finished track: tempo, key, sections and the beat underneath.

use rustfft::{num_complex::Complex, FftPlanner};
use serde::Serialize;
use std::f32::consts::TAU;

const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
const HOP: usize = 240;
const WINDOW: usize = 1024;

#[derive(Serialize, Clone, Debug)]
pub struct Part {
    pub name: String,
    pub bars: u32,
    pub energy: u8,
    pub has_kick: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct Reading {
    pub tempo: f32,
    /// Seconds to the first bar line.
    pub first_bar: f32,
    pub key: String,
    pub sections: Vec<Part>,
    /// Sixteen steps of one bar: x where the kick lands.
    pub kick: String,
    /// The same for the bass, between the kicks.
    pub bass: String,
    /// The bass note in each of four bars of the fullest section.
    pub bass_notes: Vec<String>,
}

/// Energy in each frequency bin, frame by frame, up to `top_hz`.
fn frames(mono: &[f32], sr: f32, window: usize, hop: usize, top_hz: f32) -> Vec<Vec<f32>> {
    let fft = FftPlanner::new().plan_fft_forward(window);
    let bins = ((top_hz / sr * window as f32) as usize).min(window / 2);
    let shape: Vec<f32> = (0..window)
        .map(|i| 0.5 - 0.5 * (TAU * i as f32 / window as f32).cos())
        .collect();
    (0..mono.len().saturating_sub(window) / hop + 1)
        .map(|n| {
            let mut buf: Vec<Complex<f32>> = (0..window)
                .map(|i| {
                    let v = mono.get(n * hop + i).copied().unwrap_or(0.0);
                    Complex::new(v * shape[i], 0.0)
                })
                .collect();
            fft.process(&mut buf);
            buf[..bins].iter().map(|c| c.norm_sqr()).collect()
        })
        .collect()
}

fn band(frame: &[f32], sr: f32, window: usize, lo: f32, hi: f32) -> f32 {
    let at = |hz: f32| ((hz / sr * window as f32) as usize).min(frame.len());
    frame[at(lo)..at(hi)].iter().sum()
}

/// How much `onsets` repeats `per_second` times a second, and when it first does.
fn pulse(onsets: &[f32], frames_per_second: f32, per_second: f32) -> (f32, f32) {
    let step = Complex::from_polar(1.0, -TAU * per_second / frames_per_second);
    let mut turn = Complex::new(1.0f32, 0.0);
    let mut sum = Complex::new(0.0f32, 0.0);
    for (i, &v) in onsets.iter().enumerate() {
        sum += turn * v;
        turn *= step;
        if i % 512 == 0 {
            turn /= turn.norm();
        }
    }
    let first = (-sum.arg() / TAU).rem_euclid(1.0) / per_second;
    (sum.norm(), first)
}

fn tempo(onsets: &[f32], fps: f32) -> f32 {
    let score =
        |bpm: f32| pulse(onsets, fps, bpm / 60.0).0 + 0.5 * pulse(onsets, fps, bpm / 30.0).0;
    let search = |from: f32, to: f32, step: f32| {
        let n = ((to - from) / step) as usize;
        (0..=n)
            .map(|i| from + i as f32 * step)
            .map(|bpm| (bpm, score(bpm)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(138.0, |x| x.0)
    };
    // Trance sits between these.
    let rough = search(110.0, 160.0, 0.1);
    let mut bpm = search(rough - 0.1, rough + 0.1, 0.005);
    if (bpm - bpm.round()).abs() < 0.12 {
        bpm = bpm.round();
    }
    bpm
}

/// Weight of each of the twelve notes between two frequencies.
fn chroma<'a>(
    frames: impl Iterator<Item = &'a Vec<f32>>,
    sr: f32,
    window: usize,
    lo: f32,
    hi: f32,
) -> [f32; 12] {
    let mut notes = [0.0f32; 12];
    let bin = sr / window as f32;
    for frame in frames {
        for i in (lo / bin) as usize..((hi / bin) as usize).min(frame.len() - 1) {
            // Only peaks, so hiss and drums count for less.
            if i == 0 || frame[i] < frame[i - 1] || frame[i] < frame[i + 1] {
                continue;
            }
            let (a, b, c) = (frame[i - 1].sqrt(), frame[i].sqrt(), frame[i + 1].sqrt());
            let nudge = 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-9);
            let midi = 69.0 + 12.0 * ((i as f32 + nudge) * bin / 440.0).log2();
            notes[midi.round().rem_euclid(12.0) as usize] += b;
        }
    }
    notes
}

fn key(notes: [f32; 12]) -> String {
    // Krumhansl and Kessler's measurements of how much each degree belongs.
    const MAJOR: [f32; 12] = [
        6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
    ];
    const MINOR: [f32; 12] = [
        6.33, 2.68, 3.52, 5.38, 2.6, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
    ];
    let match_of = |profile: &[f32; 12], root: usize| {
        let a = notes.iter().sum::<f32>() / 12.0;
        let b = profile.iter().sum::<f32>() / 12.0;
        let (mut top, mut x, mut y) = (0.0, 0.0f32, 0.0f32);
        for i in 0..12 {
            let (p, q) = (notes[(root + i) % 12] - a, profile[i] - b);
            top += p * q;
            x += p * p;
            y += q * q;
        }
        top / (x * y).sqrt().max(1e-9)
    };
    (0..12)
        .flat_map(|r| [(r, "major", &MAJOR), (r, "minor", &MINOR)])
        .max_by(|a, b| match_of(a.2, a.0).total_cmp(&match_of(b.2, b.0)))
        .map_or_else(|| "A minor".into(), |k| format!("{} {}", NAMES[k.0], k.1))
}

fn db(power: f32) -> f32 {
    10.0 * power.max(1e-9).log10()
}

/// Group bars into sections, eight at a time, and name them.
fn sections(bars: &[[f32; 4]]) -> Vec<Part> {
    let mean = |range: &[[f32; 4]]| -> [f32; 4] {
        std::array::from_fn(|k| range.iter().map(|b| b[k]).sum::<f32>() / range.len() as f32)
    };
    // (bars, features)
    let mut groups: Vec<(usize, [f32; 4])> = Vec::new();
    for chunk in bars.chunks(8) {
        let now = mean(chunk);
        match groups.last_mut() {
            Some((n, f))
                if *n + chunk.len() <= 64
                    && f.iter().zip(now).all(|(a, b)| (a - b).abs() < 3.0) =>
            {
                let total = (*n + chunk.len()) as f32;
                for k in 0..4 {
                    f[k] = (f[k] * *n as f32 + now[k] * chunk.len() as f32) / total;
                }
                *n += chunk.len();
            }
            _ => groups.push((chunk.len(), now)),
        }
    }
    let loudest = groups.iter().map(|g| g.1[0]).fold(f32::MIN, f32::max);
    let heaviest = groups.iter().map(|g| g.1[1]).fold(f32::MIN, f32::max);
    let mut parts: Vec<Part> = Vec::new();
    let mut used: Vec<String> = Vec::new();
    for (i, &(n, f)) in groups.iter().enumerate() {
        let energy = (10.0 - (loudest - f[0]) / 1.5).round().clamp(1.0, 10.0) as u8;
        let has_kick = f[1] > heaviest - 8.0;
        let after_break = parts.last().is_some_and(|p| !p.has_kick);
        let next_louder = groups.get(i + 1).is_some_and(|g| g.1[0] > f[0] + 1.5);
        let base = if i == 0 {
            "Intro"
        } else if i + 1 == groups.len() && energy < 9 {
            "Outro"
        } else if after_break && next_louder {
            "Build"
        } else if !has_kick {
            "Breakdown"
        } else if energy >= 9 {
            "Drop"
        } else {
            "Groove"
        };
        let count = used.iter().filter(|u| *u == base).count();
        used.push(base.into());
        parts.push(Part {
            name: if count == 0 {
                base.into()
            } else {
                format!("{base} {}", count + 1)
            },
            bars: n as u32,
            energy,
            has_kick,
        });
    }
    parts
}

fn steps(values: &[f32; 16], skip: &str, share: f32) -> String {
    let skipped: Vec<bool> = skip.chars().map(|c| c == 'x').collect();
    let open = |i: usize| !skipped.get(i).copied().unwrap_or(false);
    let top = (0..16)
        .filter(|&i| open(i))
        .map(|i| values[i])
        .fold(0.0f32, f32::max);
    (0..16)
        .map(|i| {
            if open(i) && top > 0.0 && values[i] > top * share {
                'x'
            } else {
                '.'
            }
        })
        .collect()
}

/// Read a whole track. Needs at least eight bars of it.
pub fn read(audio: &[[f32; 2]], sample_rate: u32) -> Result<Reading, String> {
    let sr = sample_rate as f32;
    let mono: Vec<f32> = audio.iter().map(|s| 0.5 * (s[0] + s[1])).collect();
    if mono.len() < sample_rate as usize * 10 {
        return Err("that is too short to read; give at least 15 seconds".into());
    }
    let short = frames(&mono, sr, WINDOW, HOP, 12_000.0);
    let fps = sr / HOP as f32;
    // Each frame's low, middle and high power.
    let bands: Vec<[f32; 3]> = short
        .iter()
        .map(|f| {
            [
                band(f, sr, WINDOW, 20.0, 150.0),
                band(f, sr, WINDOW, 150.0, 2500.0),
                band(f, sr, WINDOW, 2500.0, 12_000.0),
            ]
        })
        .collect();
    // Where the low end jumps up: the kicks, mostly.
    let onsets: Vec<f32> = std::iter::once(0.0)
        .chain(
            bands
                .windows(2)
                .map(|w| (w[1][0].sqrt() - w[0][0].sqrt()).max(0.0)),
        )
        .collect();
    let bpm = tempo(&onsets, fps);
    // The click at the start of a kick places the beat better than its low end,
    // which arrives late.
    let clicks: Vec<f32> = std::iter::once(0.0)
        .chain(bands.windows(2).map(|w| {
            (0..3)
                .map(|k| (w[1][k].sqrt() - w[0][k].sqrt()).max(0.0))
                .sum()
        }))
        .collect();
    let phase = pulse(&clicks, fps, bpm / 60.0).1;
    // A jump shows as the sound reaches the middle of the window.
    let late = WINDOW as f32 * 0.5 / sr;
    let beat = 60.0 / bpm;
    let mut first = (phase + late).rem_euclid(beat);
    if first > beat * 0.9 {
        first -= beat;
    }

    let total = mono.len() as f32 / sr;
    let span = |from: f32, to: f32| {
        let a = ((from * fps) as usize).min(bands.len().saturating_sub(1));
        let b = ((to * fps) as usize).clamp(a + 1, bands.len());
        let mut sum = [0.0f32; 3];
        for f in &bands[a..b] {
            (0..3).for_each(|k| sum[k] += f[k]);
        }
        sum.map(|v| v / (b - a) as f32)
    };
    let features = |from: f32, to: f32| {
        let [l, m, h] = span(from, to);
        [db(l + m + h), db(l), db(m), db(h)]
    };
    // Which beat starts the bar: the one where changes line up best.
    let beats = ((total - first) / beat) as usize;
    let per_beat: Vec<[f32; 4]> = (0..beats)
        .map(|i| features(first + i as f32 * beat, first + (i + 1) as f32 * beat))
        .collect();
    let jolt = |offset: usize| {
        let bars: Vec<[f32; 4]> = per_beat[offset..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| std::array::from_fn(|k| c.iter().map(|b| b[k]).sum::<f32>() / 4.0))
            .collect();
        bars.windows(2)
            .map(|w| (0..4).map(|k| (w[1][k] - w[0][k]).powi(2)).sum::<f32>())
            .sum::<f32>()
    };
    let mut offset = 0;
    let mut sharpest = jolt(0);
    for k in 1..4.min(beats) {
        let now = jolt(k);
        if now > sharpest * 1.15 {
            (offset, sharpest) = (k, now);
        }
    }
    let first_bar = (first + offset as f32 * beat).max(0.0);
    let bar = beat * 4.0;
    let count = (((total - first_bar) / bar + 0.25) as usize).min(512);
    if count < 8 {
        return Err("that is too short to read; give at least eight bars".into());
    }
    let bars: Vec<[f32; 4]> = (0..count)
        .map(|i| features(first_bar + i as f32 * bar, first_bar + (i + 1) as f32 * bar))
        .collect();
    let parts = sections(&bars);

    // The fullest section with a kick shows the groove best.
    let mut start = 0;
    let mut best = (0, 8.min(count), 0u8);
    for p in &parts {
        let n = p.bars as usize;
        if p.has_kick && p.energy > best.2 {
            best = (start, n, p.energy);
        }
        start += n;
    }
    let (from_bar, length, _) = best;
    let step = bar / 16.0;
    let mut kick_at = [0.0f32; 16];
    let mut bass_at = [0.0f32; 16];
    for b in from_bar..from_bar + length.min(16) {
        for s in 0..16 {
            let t = first_bar + b as f32 * bar + s as f32 * step;
            let frame = |t: f32| ((t * fps) as usize).min(onsets.len() - 1);
            let near = frame(t - late - 0.02)..=frame(t - late + 0.07);
            kick_at[s] += near.map(|i| onsets[i]).fold(0.0f32, f32::max);
            bass_at[s] += span(t + step * 0.2, t + step * 0.8)[0].sqrt();
        }
    }
    // Off-beat bass can hit as hard as a kick. When all four beats have a
    // strong hit, as trance almost always does, those are the kick.
    let loudest = kick_at.iter().copied().fold(0.0f32, f32::max);
    let kick = if (0..4).all(|b| kick_at[b * 4] > loudest * 0.5) {
        "x...x...x...x...".to_string()
    } else {
        steps(&kick_at, "................", 0.75)
    };
    let bass = steps(&bass_at, &kick, 0.75);

    let long = frames(&mono, sr, 8192, 2048, 2500.0);
    let at = |t: f32| (((t * sr) as usize) / 2048).min(long.len() - 1);
    let bass_notes = (0..4)
        .map(|i| {
            let from = first_bar + (from_bar + i) as f32 * bar;
            let heard = chroma(
                long[at(from)..=at(from + bar - 0.2)].iter(),
                sr,
                8192,
                35.0,
                250.0,
            );
            let note = (0..12).max_by(|&a, &b| heard[a].total_cmp(&heard[b]));
            let note = note.unwrap_or(9);
            // Low enough to be a bass, whichever note it is.
            format!("{}{}", NAMES[note], if note >= 4 { 1 } else { 2 })
        })
        .collect();

    Ok(Reading {
        tempo: bpm,
        first_bar,
        key: key(chroma(long.iter().step_by(2), sr, 8192, 60.0, 2000.0)),
        sections: parts,
        kick,
        bass,
        bass_notes,
    })
}
