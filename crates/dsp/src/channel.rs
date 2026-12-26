//! Tone and level control for a mixer strip.

use crate::{db_to_gain, Stereo};
use std::f32::consts::PI;

#[derive(Clone, Copy)]
enum Shape {
    LowShelf,
    Bell,
    HighShelf,
}

fn band(audio: &mut Stereo, shape: Shape, hz: f32, db: f32, sample_rate: f32) {
    if db.abs() < 0.05 {
        return;
    }
    let a = 10f32.powf(db / 40.0);
    let w = 2.0 * PI * hz / sample_rate;
    let (cos, alpha) = (w.cos(), w.sin() / 2.0 * std::f32::consts::SQRT_2);
    let shelf = 2.0 * a.sqrt() * alpha;
    let (b, d) = match shape {
        Shape::LowShelf => (
            [
                a * ((a + 1.0) - (a - 1.0) * cos + shelf),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                a * ((a + 1.0) - (a - 1.0) * cos - shelf),
            ],
            [
                (a + 1.0) + (a - 1.0) * cos + shelf,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                (a + 1.0) + (a - 1.0) * cos - shelf,
            ],
        ),
        Shape::HighShelf => (
            [
                a * ((a + 1.0) + (a - 1.0) * cos + shelf),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                a * ((a + 1.0) + (a - 1.0) * cos - shelf),
            ],
            [
                (a + 1.0) - (a - 1.0) * cos + shelf,
                2.0 * ((a - 1.0) - (a + 1.0) * cos),
                (a + 1.0) - (a - 1.0) * cos - shelf,
            ],
        ),
        Shape::Bell => (
            [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
            [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
        ),
    };
    let (b0, b1, b2) = (b[0] / d[0], b[1] / d[0], b[2] / d[0]);
    let (a1, a2) = (d[1] / d[0], d[2] / d[0]);
    for c in 0..2 {
        let (mut z1, mut z2) = (0.0, 0.0);
        for s in audio.iter_mut() {
            let x = s[c];
            let y = b0 * x + z1;
            z1 = b1 * x - a1 * y + z2;
            z2 = b2 * x - a2 * y;
            s[c] = y;
        }
    }
}

/// Three broad tone controls: lows, middle and highs, in decibels.
pub fn tone(audio: &mut Stereo, low_db: f32, mid_db: f32, high_db: f32, sample_rate: f32) {
    band(audio, Shape::LowShelf, 130.0, low_db, sample_rate);
    band(audio, Shape::Bell, 1100.0, mid_db, sample_rate);
    band(audio, Shape::HighShelf, 6500.0, high_db, sample_rate);
}

/// Turn down what is above `threshold_db`, both channels together.
pub fn compress(
    audio: &mut Stereo,
    threshold_db: f32,
    ratio: f32,
    makeup_db: f32,
    sample_rate: f32,
) {
    let attack = (-1.0 / (0.01 * sample_rate)).exp();
    let release = (-1.0 / (0.12 * sample_rate)).exp();
    let threshold = db_to_gain(threshold_db);
    let makeup = db_to_gain(makeup_db);
    let mut level = 0.0f32;
    for s in audio.iter_mut() {
        let input = s[0].abs().max(s[1].abs());
        let coeff = if input > level { attack } else { release };
        level = input + (level - input) * coeff;
        let gain = if level > threshold {
            (level / threshold).powf(1.0 / ratio - 1.0)
        } else {
            1.0
        };
        s[0] *= gain * makeup;
        s[1] *= gain * makeup;
    }
}

/// Narrow the lows to the middle, where club systems want them.
pub fn centre_bass(audio: &mut Stereo, below_hz: f32, sample_rate: f32) {
    let mut high = crate::filter::Svf::default();
    high.set(below_hz, 0.0, sample_rate);
    for s in audio.iter_mut() {
        let mid = 0.5 * (s[0] + s[1]);
        let side = high.process(crate::filter::Kind::High, 0.5 * (s[0] - s[1]));
        *s = [mid + side, mid - side];
    }
}
