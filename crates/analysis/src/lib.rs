//! Numbers and pictures describing a sound, standing in for ears.

pub mod track;

use rustfft::{num_complex::Complex, FftPlanner};
use serde::Serialize;

#[derive(Serialize, Clone, Copy, Debug, Default)]
pub struct Measures {
    /// Until it falls silent (40 dB below its loudest).
    pub seconds: f32,
    /// Time to reach half its loudest.
    pub attack_ms: f32,
    /// Where the energy sits: higher is brighter.
    pub brightness_hz: f32,
    /// Share of energy below 150 Hz.
    pub low_share: f32,
    /// Strongest frequency.
    pub main_hz: f32,
    /// 0 is a clear tone, 1 is pure hiss.
    pub noisiness: f32,
    /// 0 is mono; larger is wider.
    pub width: f32,
    pub loudness_db: f32,
    pub peak_db: f32,
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

fn power_spectrum(signal: &[f32]) -> Vec<f32> {
    let n = signal.len().next_power_of_two().clamp(1 << 12, 1 << 18);
    // Long signals are averaged in blocks of n.
    let fft = FftPlanner::new().plan_fft_forward(n);
    let mut power = vec![0.0f32; n / 2];
    for block in signal.chunks(n) {
        let mut buf = vec![Complex::new(0.0, 0.0); n];
        let len = block.len();
        for (i, (b, v)) in buf.iter_mut().zip(block).enumerate() {
            // Soften only the edges, so the attack of a drum still counts.
            let edge = (i.min(len - 1 - i) as f32 / 64.0).min(1.0);
            b.re = v * edge;
        }
        fft.process(&mut buf);
        for (p, c) in power.iter_mut().zip(&buf) {
            *p += c.norm_sqr();
        }
    }
    power
}

pub fn measure(audio: &[[f32; 2]], sample_rate: u32) -> Measures {
    if audio.is_empty() {
        return Measures::default();
    }
    let sr = sample_rate as f32;
    let mono: Vec<f32> = audio.iter().map(|s| 0.5 * (s[0] + s[1])).collect();
    let side: f32 = audio.iter().map(|s| (0.5 * (s[0] - s[1])).powi(2)).sum();
    let mid: f32 = mono.iter().map(|v| v * v).sum();
    let peak = audio.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
    let floor = peak * 0.01;
    let last = mono.iter().rposition(|v| v.abs() > floor).unwrap_or(0);
    let mono_peak = mono.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let attack = mono
        .iter()
        .position(|v| v.abs() >= mono_peak * 0.5)
        .unwrap_or(0);

    let audible = &mono[..=last];
    let power = power_spectrum(audible);
    let bin = sr / (power.len() * 2) as f32;
    let total: f32 = power.iter().sum::<f32>().max(1e-20);
    let centroid = power
        .iter()
        .enumerate()
        .map(|(i, p)| i as f32 * bin * p)
        .sum::<f32>()
        / total;
    let low: f32 = power.iter().take((150.0 / bin) as usize).sum();
    let strongest = power
        .iter()
        .enumerate()
        .skip((20.0 / bin) as usize)
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0.0, |(i, _)| i as f32 * bin);
    // Flatness: geometric over arithmetic mean, in the range that matters.
    let range = &power[(100.0 / bin) as usize..((12_000.0 / bin) as usize).min(power.len())];
    let mean = range.iter().sum::<f32>() / range.len() as f32;
    let log_mean = range.iter().map(|p| (p + 1e-12).ln()).sum::<f32>() / range.len() as f32;

    Measures {
        seconds: (last + 1) as f32 / sr,
        attack_ms: attack as f32 / sr * 1000.0,
        brightness_hz: centroid,
        low_share: low / total,
        main_hz: strongest,
        noisiness: (log_mean.exp() / mean.max(1e-20)).clamp(0.0, 1.0),
        width: (side / mid.max(1e-20)).sqrt(),
        loudness_db: db((mid / mono.len() as f32).sqrt()),
        peak_db: db(peak),
    }
}

/// Names and edges of the ranges a whole mix is judged by.
pub const BANDS: [(&str, f32, f32); 6] = [
    ("sub", 20.0, 60.0),
    ("bass", 60.0, 200.0),
    ("low middle", 200.0, 500.0),
    ("middle", 500.0, 2000.0),
    ("presence", 2000.0, 6000.0),
    ("air", 6000.0, 20000.0),
];

/// How a finished mix measures.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Balance {
    pub lufs: f32,
    /// dBTP.
    pub true_peak_db: f32,
    /// Each range of `BANDS`, in dB relative to the whole.
    pub bands_db: [f32; 6],
    /// Loud moments above the average, in dB: low means squashed.
    pub crest_db: f32,
    /// Level lost when played in mono, in dB.
    pub mono_loss_db: f32,
}

pub fn balance(audio: &[[f32; 2]], sample_rate: u32) -> Balance {
    const N: usize = 1 << 14;
    let fft = FftPlanner::new().plan_fft_forward(N);
    let mut power = vec![0.0f64; N / 2];
    for block in audio.chunks(N) {
        for c in 0..2 {
            let mut buf = vec![Complex::new(0.0f32, 0.0); N];
            for (i, (b, s)) in buf.iter_mut().zip(block).enumerate() {
                let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos();
                b.re = s[c] * w;
            }
            fft.process(&mut buf);
            for (p, v) in power.iter_mut().zip(&buf) {
                *p += f64::from(v.norm_sqr());
            }
        }
    }
    let bin = sample_rate as f32 / N as f32;
    let total = power.iter().sum::<f64>().max(1e-20);
    let bands_db = BANDS.map(|(_, lo, hi)| {
        let from = (lo / bin) as usize;
        let to = ((hi / bin) as usize).min(N / 2);
        let part: f64 = power[from..to].iter().sum();
        10.0 * (part / total).max(1e-9).log10() as f32
    });
    let count = (audio.len() * 2).max(1) as f32;
    let square = audio.iter().flatten().map(|v| v * v).sum::<f32>() / count;
    let peak = audio.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
    let mono = audio
        .iter()
        .map(|s| (0.5 * (s[0] + s[1])).powi(2))
        .sum::<f32>()
        / audio.len().max(1) as f32;
    Balance {
        lufs: dsp::meter::lufs(audio),
        true_peak_db: dsp::meter::true_peak_db(audio),
        bands_db,
        crest_db: db(peak) - db(square.sqrt()),
        mono_loss_db: (db(square.sqrt()) - db(mono.sqrt())).max(0.0),
    }
}

const W: usize = 800;
const WAVE_H: usize = 140;
const SPEC_H: usize = 220;

/// A PNG: the waveform above, the frequencies over time below (20 Hz to 20 kHz).
pub fn picture(audio: &[[f32; 2]], sample_rate: u32) -> Vec<u8> {
    let height = WAVE_H + SPEC_H;
    let mut rgb = vec![[12u8, 19, 22]; W * height];
    let mono: Vec<f32> = audio.iter().map(|s| 0.5 * (s[0] + s[1])).collect();
    let peak = mono.iter().fold(1e-9f32, |m, v| m.max(v.abs()));

    const N: usize = 2048;
    let fft = FftPlanner::new().plan_fft_forward(N);
    for x in 0..W {
        let from = x * mono.len() / W;
        let to = ((x + 1) * mono.len() / W).max(from + 1).min(mono.len());
        let slice = &mono[from.min(to)..to];
        let lo = slice.iter().fold(0.0f32, |m, v| m.min(*v)) / peak;
        let hi = slice.iter().fold(0.0f32, |m, v| m.max(*v)) / peak;
        let y = |v: f32| ((1.0 - v) * 0.5 * (WAVE_H - 1) as f32) as usize;
        for row in y(hi)..=y(lo) {
            rgb[row * W + x] = [88, 184, 174];
        }

        let mut buf: Vec<Complex<f32>> = (0..N)
            .map(|i| {
                let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos();
                let at = (from + i).checked_sub(N / 2);
                let v = at.and_then(|j| mono.get(j)).copied().unwrap_or(0.0);
                Complex::new(v * w, 0.0)
            })
            .collect();
        fft.process(&mut buf);
        for row in 0..SPEC_H {
            let frac = 1.0 - row as f32 / (SPEC_H - 1) as f32;
            let hz = 20.0 * 1000f32.powf(frac);
            let bin = ((hz / sample_rate as f32 * N as f32) as usize).min(N / 2 - 1);
            let level = db(buf[bin].norm() / (N as f32 / 4.0) / peak);
            let t = ((level + 80.0) / 80.0).clamp(0.0, 1.0);
            rgb[(WAVE_H + row) * W + x] = [
                (12.0 + 243.0 * t * t) as u8,
                (19.0 + 180.0 * t) as u8,
                (30.0 + 110.0 * t * (1.0 - t) * 2.0) as u8,
            ];
        }
    }

    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, W as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    // Writing into memory with a matching size cannot fail.
    encoder
        .write_header()
        .and_then(|mut w| w.write_image_data(rgb.as_flattened()))
        .expect("encode png");
    out
}
