//! Oscillators built from sine waves only.
//!
//! `Stack` waves are sums of sines at whole-number multiples of the note. One
//! table is kept per octave, holding only the harmonics that fit below
//! `LIMIT_HZ`, so they cannot alias.

use std::f32::consts::TAU;

const SIZE: usize = 8192;
const LIMIT_HZ: f32 = 20_000.0;
const LOWEST_HZ: f32 = 20.0;
const OCTAVES: usize = 11;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wave {
    Sine,
    /// Every harmonic: bright and buzzy.
    Saw,
    /// Odd harmonics: hollow.
    Square,
}

pub struct Tables {
    saw: Vec<Vec<f32>>,
    square: Vec<Vec<f32>>,
}

fn build(odd_only: bool) -> Vec<Vec<f32>> {
    let sine: Vec<f32> = (0..SIZE)
        .map(|i| (TAU * i as f32 / SIZE as f32).sin())
        .collect();
    (0..OCTAVES)
        .map(|octave| {
            // Highest note this table serves.
            let top = LOWEST_HZ * 2f32.powi(octave as i32 + 1);
            let harmonics = ((LIMIT_HZ / top) as usize).clamp(1, 1024);
            let mut table = vec![0.0f32; SIZE];
            for h in (1..=harmonics).filter(|h| !odd_only || h % 2 == 1) {
                let amp = 1.0 / h as f32;
                for (i, v) in table.iter_mut().enumerate() {
                    *v += amp * sine[(i * h) % SIZE];
                }
            }
            let max = table.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            table.iter_mut().for_each(|v| *v /= max);
            table
        })
        .collect()
}

impl Default for Tables {
    fn default() -> Self {
        Self {
            saw: build(false),
            square: build(true),
        }
    }
}

impl Tables {
    /// Value of `wave` at `phase` (in cycles) for a note of `hz`.
    pub fn read(&self, wave: Wave, phase: f32, hz: f32) -> f32 {
        let phase = phase - phase.floor();
        let set = match wave {
            Wave::Sine => return (TAU * phase).sin(),
            Wave::Saw => &self.saw,
            Wave::Square => &self.square,
        };
        let octave = (hz.abs().max(LOWEST_HZ) / LOWEST_HZ).log2() as usize;
        let table = &set[octave.min(OCTAVES - 1)];
        let pos = phase * SIZE as f32;
        let i = pos as usize % SIZE;
        let frac = pos.fract();
        table[i] + (table[(i + 1) % SIZE] - table[i]) * frac
    }

    /// Between shapes: 0 sine, 1 square, 2 saw, 3 a thin pulse.
    pub fn morph(&self, position: f32, phase: f32, hz: f32) -> f32 {
        let position = position.clamp(0.0, 3.0);
        let shape = |i: usize| match i {
            0 => self.read(Wave::Sine, phase, hz),
            1 => self.read(Wave::Square, phase, hz),
            2 => self.read(Wave::Saw, phase, hz),
            // Two saws a little apart, subtracted: a narrow pulse.
            _ => 0.8 * (self.read(Wave::Saw, phase, hz) - self.read(Wave::Saw, phase + 0.12, hz)),
        };
        let low = (position as usize).min(2);
        let blend = position - low as f32;
        shape(low) * (1.0 - blend) + shape(low + 1) * blend
    }
}
