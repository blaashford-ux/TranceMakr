//! Renders one note of a patch.

use crate::patch::Patch;
use dsp::filter::{Kind, Svf};
use dsp::osc::{Tables, Wave};
use dsp::{midi_to_hz, resample, Stereo};
use project::{FilterKind, Op};
use std::f32::consts::TAU;

/// Work at a multiple of the output rate when a step creates new harmonics.
const OVERSAMPLE: usize = 4;

fn envelope(t: f32, held: f32, (attack, decay, sustain, release): (f32, f32, f32, f32)) -> f32 {
    let attack = attack.max(0.001);
    let level = |t: f32| {
        if t < attack {
            t / attack
        } else {
            // Exponential-style fall towards the held level.
            let x = ((t - attack) / decay.max(0.001)).min(1.0);
            sustain + (1.0 - sustain) * (1.0 - x).powi(3)
        }
    };
    if t < held {
        level(t)
    } else {
        let x = ((t - held) / release.max(0.003)).min(1.0);
        level(held) * (1.0 - x).powi(2)
    }
}

fn glide(from: f32, to: f32, time: f32, t: f32) -> f32 {
    let x = (t / time.max(0.001)).min(1.0);
    // Falls are fast then settle, like a drum. Rises gather speed, like a build.
    let left = if to > from {
        1.0 - x * x
    } else {
        (1.0 - x).powi(3)
    };
    to + (from - to) * left
}

pub fn render(
    patch: &Patch,
    tables: &Tables,
    note: f32,
    held: f32,
    velocity: f32,
    rate: u32,
) -> Stereo {
    let non_linear = patch.fm.is_some() || patch.ring.is_some() || patch.drive > 0.0;
    let factor = if non_linear { OVERSAMPLE } else { 1 };
    let sr = (rate as usize * factor) as f32;
    let (bursts, gap) = patch.bursts;
    let release = patch.shape.3.max(0.003);
    let length = held + release + (bursts - 1) as f32 * gap;
    let samples = (length * sr) as usize + 1;

    let wave = match patch.wave {
        project::Wave::Sine => Wave::Sine,
        project::Wave::Saw => Wave::Saw,
        project::Wave::Square => Wave::Square,
    };
    let base_hz = midi_to_hz(note);
    let mut channels = [vec![0.0f32; samples], vec![0.0f32; samples]];

    let copies = patch.copies;
    for copy in 0..copies {
        // Position of this copy, -1 (left, flat) to 1 (right, sharp).
        let spread = if copies == 1 {
            0.0
        } else {
            copy as f32 / (copies - 1) as f32 * 2.0 - 1.0
        };
        let detune = 2f32.powf(spread * patch.cents / 1200.0);
        let angle = (spread * patch.width + 1.0) * TAU / 8.0;
        let pan = [angle.cos(), angle.sin()];
        let norm = 1.0 / (copies as f32).sqrt();
        // Scattered but repeatable starting points stop the copies piling up.
        let mut phase = if copies == 1 {
            0.0
        } else {
            (copy as f32 * 0.618_034).fract()
        };
        let mut mod_phase = 0.0f32;
        let mut ring_phase = 0.25f32;
        let mut sub_phase = 0.0f32;
        let (mut y1, mut y2) = (0.0f32, 0.0f32);

        for i in 0..samples {
            let t = i as f32 / sr;
            let bend = patch.pitch.map_or(0.0, |(a, b, time)| glide(a, b, time, t));
            let hz = base_hz * detune * 2f32.powf(bend / 12.0);
            let mut offset = 0.0;
            if let Some((ratio, amount, feedback, decay)) = patch.fm {
                let fade = if decay > 0.0 { (-t / decay).exp() } else { 1.0 };
                let m = (TAU * mod_phase + feedback * 0.5 * (y1 + y2)).sin();
                y2 = y1;
                y1 = m;
                offset = m * amount * fade / TAU;
                mod_phase = (mod_phase + hz * ratio / sr).fract();
            }
            let mut v = tables.read(wave, phase + offset, hz);
            if let Some((ratio, mix)) = patch.ring {
                v *= 1.0 - mix + mix * (TAU * ring_phase).sin();
                ring_phase = (ring_phase + hz * ratio / sr).fract();
            }
            if patch.sub > 0.0 && copy == 0 {
                v += patch.sub * (TAU * sub_phase).sin() / (norm * pan[0]);
                sub_phase = (sub_phase + hz * 0.5 / sr).fract();
            }
            phase = (phase + hz / sr).fract();
            channels[0][i] += v * norm * pan[0];
            channels[1][i] += v * norm * pan[1];
        }
    }

    for channel in &mut channels {
        if patch.drive > 0.0 {
            let gain = 1.0 + patch.drive * 6.0;
            let makeup = 1.0 / gain.min(3.0).tanh();
            channel
                .iter_mut()
                .for_each(|v| *v = (*v * gain).tanh() * makeup);
        }
        let mut main = Svf::default();
        let mut low_cut = Svf::default();
        if patch.low_cut > 0.0 {
            low_cut.set(patch.low_cut, 0.0, sr);
        }
        for (i, v) in channel.iter_mut().enumerate() {
            if let Some((kind, from, to, time, resonance)) = patch.filter {
                if i % (16 * factor) == 0 {
                    // Glide in octaves, which is how pitch is heard.
                    let cutoff = 2f32.powf(glide(from.log2(), to.log2(), time, i as f32 / sr));
                    main.set(cutoff, resonance, sr);
                }
                let kind = match kind {
                    FilterKind::Low => Kind::Low,
                    FilterKind::High => Kind::High,
                    FilterKind::Band => Kind::Band,
                };
                *v = main.process(kind, *v);
            }
            if patch.low_cut > 0.0 {
                *v = low_cut.process(Kind::High, *v);
            }
        }
    }

    let [left, right] = channels.map(|c| resample::downsample(&c, factor));
    let sr = rate as f32;
    let fade = (0.002 * sr) as usize;
    let len = left.len();
    let mut out: Stereo = (0..len)
        .map(|i| {
            let t = i as f32 / sr;
            let amp: f32 = (0..bursts)
                .map(|b| {
                    let local = t - b as f32 * gap;
                    if local < 0.0 {
                        0.0
                    } else if b + 1 < bursts {
                        // Earlier bursts are short; the last one rings.
                        envelope(local, gap * 0.8, (patch.shape.0, gap, 0.0, gap * 0.2))
                    } else {
                        envelope(local, held, patch.shape)
                    }
                })
                .fold(0.0, f32::max);
            let edge = ((len - 1 - i) as f32 / fade as f32).min(1.0);
            let g = amp * velocity * edge;
            [left[i] * g, right[i] * g]
        })
        .collect();

    for op in &patch.frozen {
        match *op {
            Op::Reverse => out.reverse(),
            Op::Speed { semitones } => out = resample::speed(&out, 2f32.powf(semitones / 12.0)),
            Op::Slice { start, end } => {
                let a = (start.clamp(0.0, 1.0) * out.len() as f32) as usize;
                let b = ((end.clamp(0.0, 1.0) * out.len() as f32) as usize).max(a);
                out = out[a..b].to_vec();
            }
            _ => {}
        }
        // Cutting or flipping audio leaves hard edges; soften both ends.
        let n = out.len();
        for i in 0..fade.min(n / 2) {
            let g = i as f32 / fade as f32;
            for c in 0..2 {
                out[i][c] *= g;
                out[n - 1 - i][c] *= g;
            }
        }
    }
    out
}
