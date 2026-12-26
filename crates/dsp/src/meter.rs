//! Loudness (ITU-R BS.1770) and true peak, for audio at 48 kHz.

use std::f32::consts::PI;

/// The K-weighting filters from BS.1770, for 48 kHz.
const STAGES: [([f64; 3], [f64; 2]); 2] = [
    (
        [1.53512485958697, -2.69169618940638, 1.19839281085285],
        [-1.69065929318241, 0.73248077421585],
    ),
    ([1.0, -2.0, 1.0], [-1.99004745483398, 0.99007225036621]),
];
const BLOCK: usize = 19_200; // 400 ms
const HOP: usize = 4_800;

/// Integrated loudness in LUFS. Silence reads as -70.
pub fn lufs(audio: &[[f32; 2]]) -> f32 {
    if audio.is_empty() {
        return -70.0;
    }
    let mut squares = vec![0.0f64; audio.len()];
    for c in 0..2 {
        let mut z = [[0.0f64; 2]; 2];
        for (sq, s) in squares.iter_mut().zip(audio) {
            let mut v = f64::from(s[c]);
            for (k, (b, a)) in STAGES.iter().enumerate() {
                let out = b[0] * v + z[k][0];
                z[k][0] = b[1] * v - a[0] * out + z[k][1];
                z[k][1] = b[2] * v - a[1] * out;
                v = out;
            }
            *sq += v * v;
        }
    }
    let block = BLOCK.min(audio.len());
    let blocks: Vec<f64> = (0..=(audio.len() - block) / HOP)
        .map(|i| squares[i * HOP..i * HOP + block].iter().sum::<f64>() / block as f64)
        .collect();
    let loudness = |power: f64| -0.691 + 10.0 * power.max(1e-20).log10();
    let mean_above = |gate: f64| {
        let kept: Vec<f64> = blocks
            .iter()
            .copied()
            .filter(|&p| loudness(p) > gate)
            .collect();
        (!kept.is_empty()).then(|| kept.iter().sum::<f64>() / kept.len() as f64)
    };
    let Some(first) = mean_above(-70.0) else {
        return -70.0;
    };
    mean_above(loudness(first) - 10.0).map_or(-70.0, |p| loudness(p) as f32)
}

const TAPS: usize = 12;
const PHASES: usize = 4;

/// Interpolation filters for the points between samples.
fn phases() -> [[f32; TAPS]; PHASES] {
    std::array::from_fn(|p| {
        let mut taps: [f32; TAPS] = std::array::from_fn(|i| {
            let x = i as f32 - (TAPS / 2 - 1) as f32 - p as f32 / PHASES as f32;
            let sinc = if x.abs() < 1e-6 {
                1.0
            } else {
                (PI * x).sin() / (PI * x)
            };
            let w = 0.5 + 0.5 * (PI * x / (TAPS / 2) as f32).cos();
            sinc * w
        });
        let sum: f32 = taps.iter().sum();
        taps.iter_mut().for_each(|t| *t /= sum);
        taps
    })
}

/// For each sample, the highest level reached between it and the next one,
/// either channel.
pub fn peaks_between(audio: &[[f32; 2]]) -> Vec<f32> {
    let filters = phases();
    (0..audio.len())
        .map(|n| {
            let mut peak = 0.0f32;
            for c in 0..2 {
                for taps in &filters {
                    let mut v = 0.0;
                    for (i, t) in taps.iter().enumerate() {
                        let at = (n + i).wrapping_sub(TAPS / 2 - 1);
                        v += t * audio.get(at).map_or(0.0, |s| s[c]);
                    }
                    peak = peak.max(v.abs());
                }
            }
            peak
        })
        .collect()
}

/// Highest level of the reconstructed signal, in dB relative to full scale.
pub fn true_peak_db(audio: &[[f32; 2]]) -> f32 {
    let peak = peaks_between(audio).into_iter().fold(0.0f32, f32::max);
    20.0 * peak.max(1e-9).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_scale_sine_measures_as_the_standard_says() {
        // A 0 dBFS 997 Hz sine in both channels is 0 LUFS.
        let tone: Vec<[f32; 2]> = (0..96_000)
            .map(|i| [(2.0 * PI * 997.0 * i as f32 / 48_000.0).sin(); 2])
            .collect();
        assert!(lufs(&tone).abs() < 0.1, "{}", lufs(&tone));
        // A quarter-rate sine sampled off its crests reads low by samples.
        let off: Vec<[f32; 2]> = (0..4800)
            .map(|i| [(PI / 2.0 * i as f32 + PI / 4.0).sin(); 2])
            .collect();
        assert!(true_peak_db(&off[100..4700]).abs() < 0.3);
    }
}
