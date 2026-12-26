//! Rate conversion: oversampled audio back down, and tape-style speed changes.

use std::f32::consts::PI;

fn sinc(x: f32) -> f32 {
    if x.abs() < 1e-6 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

/// Low-pass and keep every `factor`th sample. Removes what would alias.
pub fn downsample(input: &[f32], factor: usize) -> Vec<f32> {
    if factor <= 1 {
        return input.to_vec();
    }
    let half = 24 * factor as isize;
    let cutoff = 0.9 / factor as f32;
    let mut taps: Vec<f32> = (-half..=half)
        .map(|n| {
            let t = (n + half) as f32 / (2 * half) as f32;
            // Blackman window.
            let w = 0.42 - 0.5 * (2.0 * PI * t).cos() + 0.08 * (4.0 * PI * t).cos();
            cutoff * sinc(cutoff * n as f32) * w
        })
        .collect();
    let sum: f32 = taps.iter().sum();
    taps.iter_mut().for_each(|t| *t /= sum);

    (0..input.len() / factor)
        .map(|i| {
            let centre = (i * factor) as isize;
            let from = (centre - half).max(0);
            let to = (centre + half).min(input.len() as isize - 1);
            (from..=to)
                .map(|j| input[j as usize] * taps[(j - centre + half) as usize])
                .sum()
        })
        .collect()
}

/// Play `input` back `ratio` times as fast (higher and shorter when above 1).
pub fn speed(input: &[[f32; 2]], ratio: f32) -> Vec<[f32; 2]> {
    let len = (input.len() as f32 / ratio) as usize;
    let at = |i: isize, c: usize| {
        if i < 0 || i as usize >= input.len() {
            0.0
        } else {
            input[i as usize][c]
        }
    };
    (0..len)
        .map(|n| {
            let pos = n as f64 * f64::from(ratio);
            let i = pos.floor() as isize;
            let t = (pos - pos.floor()) as f32;
            std::array::from_fn(|c| {
                // Four-point cubic (Catmull-Rom).
                let (a, b, cc, d) = (at(i - 1, c), at(i, c), at(i + 1, c), at(i + 2, c));
                b + 0.5
                    * t
                    * (cc - a
                        + t * (2.0 * a - 5.0 * b + 4.0 * cc - d + t * (3.0 * (b - cc) + d - a)))
            })
        })
        .collect()
}
