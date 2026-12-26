//! Signal-processing building blocks. Nothing here knows about songs.

pub mod channel;
pub mod effects;
pub mod filter;
pub mod meter;
pub mod osc;
pub mod resample;

/// Stereo audio: one `[left, right]` pair per sample.
pub type Stereo = Vec<[f32; 2]>;

pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub fn midi_to_hz(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}

pub fn peak(audio: &[[f32; 2]]) -> f32 {
    audio
        .iter()
        .fold(0.0, |m, s| m.max(s[0].abs()).max(s[1].abs()))
}
