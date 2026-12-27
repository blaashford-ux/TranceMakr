//! Renders one note of a patch.

use crate::patch::Patch;
use dsp::filter::{Kind, Svf};
use dsp::osc::{Tables, Wave};
use dsp::{midi_to_hz, resample, Stereo};
use project::{FilterKind, Op, Vowel};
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

/// A burst of noise going round a delay line, losing a little each time.
struct PluckedString {
    line: Vec<f32>,
    at: usize,
    seed: u32,
    excite: usize,
    soften: f32,
    decay: f32,
    rate: f32,
}

impl PluckedString {
    fn new(rate: f32, decay: f32, brightness: f32, copy: u32) -> Self {
        Self {
            line: vec![0.0; (rate / 16.0) as usize],
            at: 0,
            seed: 0x2545_F491 ^ copy.wrapping_mul(0x9E37_79B9),
            excite: 0,
            soften: 0.5 - 0.45 * brightness.clamp(0.0, 1.0),
            decay,
            rate,
        }
    }

    fn next(&mut self, hz: f32) -> f32 {
        let len = self.line.len();
        let hz = hz.clamp(20.0, 8000.0);
        // The averaging below adds `soften` samples of its own.
        let delay = (self.rate / hz - self.soften).max(2.0);
        let back = |n: usize| self.line[(self.at + len - n.min(len - 1)) % len];
        let (whole, part) = (delay as usize, delay.fract());
        let read = |n: usize| back(n) * (1.0 - part) + back(n + 1) * part;
        let mut v = read(whole) * (1.0 - self.soften) + read(whole + 1) * self.soften;
        v *= 10f32.powf(-3.0 / (hz * self.decay));
        if self.excite <= (self.rate / hz) as usize {
            // Repeatable noise.
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 17;
            self.seed ^= self.seed << 5;
            v += (self.seed as f32 / u32::MAX as f32) * 1.4 - 0.7;
            self.excite += 1;
        }
        self.line[self.at] = v;
        self.at = (self.at + 1) % len;
        v
    }
}

/// The three strongest resonances of a voice saying each vowel.
fn formants(v: Vowel) -> [f32; 3] {
    match v {
        Vowel::A => [800.0, 1150.0, 2900.0],
        Vowel::E => [400.0, 1700.0, 2600.0],
        Vowel::I => [300.0, 2250.0, 3000.0],
        Vowel::O => [450.0, 800.0, 2830.0],
        Vowel::U => [325.0, 700.0, 2700.0],
    }
}

fn vowel(audio: &mut [f32], from: Vowel, to: Vowel, time: f32, mix: f32, sr: f32, factor: usize) {
    let (a, b) = (formants(from), formants(to));
    let mut bands = [Svf::default(); 3];
    for (i, v) in audio.iter_mut().enumerate() {
        if i % (16 * factor) == 0 {
            let x = (i as f32 / sr / time.max(0.001)).min(1.0);
            for (k, band) in bands.iter_mut().enumerate() {
                band.set(a[k] * (b[k] / a[k]).powf(x), 0.975, sr);
            }
        }
        let wet: f32 = bands
            .iter_mut()
            .zip([1.0, 0.7, 0.35])
            .map(|(band, level)| band.process(Kind::Band, *v) * level)
            .sum();
        *v = *v * (1.0 - mix) + wet * 2.0 * mix;
    }
}

/// Impose the loudness of each band of `shape` on the same band of `audio`.
fn vocode(audio: &mut Stereo, shape: &[[f32; 2]], mix: f32, sr: f32) {
    const BANDS: usize = 16;
    let attack = (-1.0 / (0.003 * sr)).exp();
    let release = (-1.0 / (0.02 * sr)).exp();
    let hz = |k: usize| 140.0 * (7500.0f32 / 140.0).powf(k as f32 / (BANDS - 1) as f32);
    let rms = |a: &[[f32; 2]]| {
        (a.iter().map(|s| s[0] * s[0] + s[1] * s[1]).sum::<f32>() / a.len().max(1) as f32).sqrt()
    };
    let mut wet = vec![[0.0f32; 2]; audio.len()];
    for k in 0..BANDS {
        let mut listen = Svf::default();
        listen.set(hz(k), 0.93, sr);
        let mut carry = [listen; 2];
        let mut level = 0.0f32;
        for (i, (w, s)) in wet.iter_mut().zip(audio.iter()).enumerate() {
            let m = shape.get(i).map_or(0.0, |s| 0.5 * (s[0] + s[1]));
            let heard = listen.process(Kind::Band, m).abs();
            let coeff = if heard > level { attack } else { release };
            level = heard + (level - heard) * coeff;
            for c in 0..2 {
                w[c] += carry[c].process(Kind::Band, s[c]) * level;
            }
        }
    }
    // Come out about as loud as went in.
    let gain = (rms(audio) / rms(&wet).max(1e-6)).min(40.0);
    for (s, w) in audio.iter_mut().zip(wet) {
        for c in 0..2 {
            s[c] = s[c] * (1.0 - mix) + w[c] * gain * mix;
        }
    }
}

/// The first `size` samples again and again, then the sound carries on.
fn stutter(audio: &[[f32; 2]], size: f32, count: u32, rush: f32) -> Stereo {
    let mut out = Stereo::new();
    let mut length = size;
    for _ in 0..count.saturating_sub(1) {
        let n = (length as usize)
            .clamp(1, audio.len().max(1))
            .min(audio.len());
        let edge = 96.min(n / 2);
        out.extend(audio[..n].iter().enumerate().map(|(i, s)| {
            let g = (i.min(n - 1 - i) as f32 / edge.max(1) as f32).min(1.0);
            [s[0] * g, s[1] * g]
        }));
        length *= 1.0 - rush;
    }
    out.extend_from_slice(audio);
    out
}

/// Play the last `len` samples ever slower until they stop.
fn tape_stop(audio: &mut Stereo, len: usize) {
    let len = len.min(audio.len());
    if len < 2 {
        return;
    }
    let tail = audio.split_off(audio.len() - len);
    for n in 0..len * 2 {
        // Speed falls evenly from 1 to 0 while `len` samples are used up.
        let pos = n as f32 - (n * n) as f32 / (4 * len) as f32;
        let i = (pos as usize).min(len - 1);
        let next = tail[(i + 1).min(len - 1)];
        let t = pos.fract();
        let fade = (1.0 - n as f32 / (len * 2) as f32).min(0.25) * 4.0;
        audio.push(std::array::from_fn(|c| {
            (tail[i][c] + (next[c] - tail[i][c]) * t) * fade
        }));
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
    let non_linear =
        patch.fm.is_some() || patch.ring.is_some() || patch.sync.is_some() || patch.drive > 0.0;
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
        let mut string = patch
            .string
            .map(|(_, decay, brightness)| PluckedString::new(sr, decay, brightness, copy));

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
            // Synced, the heard wave restarts with every cycle of the note.
            let (at, pitch_of_at) = match patch.sync {
                Some((a, b, time)) => {
                    let ratio = glide(a, b, time, t);
                    ((phase + offset).rem_euclid(1.0) * ratio, hz * ratio)
                }
                None => (phase + offset, hz),
            };
            let mut v = match patch.morph {
                Some((a, b, time)) => {
                    let position = a + (b - a) * (t / time.max(0.001)).min(1.0);
                    tables.morph(position, at, pitch_of_at)
                }
                None => tables.read(wave, at, pitch_of_at),
            };
            if let (Some(s), Some((mix, ..))) = (&mut string, patch.string) {
                v = v * (1.0 - mix) + s.next(hz) * mix;
            }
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
        if let Some((from, to, time, mix)) = patch.vowel {
            vowel(channel, from, to, time, mix, sr, factor);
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

    if let (Some((_, mix)), Some(other)) = (&patch.vocode, &patch.modulator) {
        let (other, other_note) = (&other.0, other.1);
        let shape = render(other, tables, other_note, held, 1.0, rate);
        vocode(&mut out, &shape, *mix, sr);
    }

    for op in &patch.frozen {
        match *op {
            Op::Reverse => out.reverse(),
            Op::Stutter { size, count, rush } => out = stutter(&out, size * sr, count, rush),
            Op::TapeStop { time } => tape_stop(&mut out, (time * sr) as usize),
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
