//! Effects that act on a whole stereo track: gate, pump, echo, reverb, limiter.

use crate::Stereo;

/// Chop audio into a rhythm. `pattern` holds one level (0..1) per sixteenth.
pub fn gate(
    audio: &mut Stereo,
    pattern: &[f32],
    step_samples: f32,
    depth: f32,
    smooth_samples: f32,
) {
    if pattern.is_empty() {
        return;
    }
    let coeff = (-1.0 / smooth_samples.max(1.0)).exp();
    let mut level = 0.0;
    for (i, s) in audio.iter_mut().enumerate() {
        let step = (i as f32 / step_samples) as usize % pattern.len();
        let target = 1.0 - depth * (1.0 - pattern[step]);
        level = target + (level - target) * coeff;
        s[0] *= level;
        s[1] *= level;
    }
}

/// Duck at each trigger and swell back over `recover_samples`.
pub fn pump(audio: &mut Stereo, triggers: &[usize], depth: f32, recover_samples: f32) {
    const DUCK: f32 = 96.0; // 2 ms fade down, so the duck itself cannot click
    let mut next = 0;
    let mut last: Option<usize> = None;
    let mut gain = 1.0f32;
    for (i, s) in audio.iter_mut().enumerate() {
        while next < triggers.len() && triggers[next] <= i {
            last = Some(triggers[next]);
            next += 1;
        }
        if let Some(t) = last {
            let x = ((i - t) as f32 / recover_samples).min(1.0);
            let target = 1.0 - depth * (1.0 - x * x * (3.0 - 2.0 * x));
            gain = target.max(gain - 1.0 / DUCK);
        }
        s[0] *= gain;
        s[1] *= gain;
    }
}

/// Echoes that bounce from side to side. Extends the audio to fit the tail.
pub fn ping_pong(audio: &mut Stereo, delay_samples: usize, feedback: f32, mix: f32) {
    if mix <= 0.0 || delay_samples == 0 {
        return;
    }
    let feedback = feedback.clamp(0.0, 0.9);
    audio.resize(audio.len() + delay_samples * 6, [0.0; 2]);
    let mut line = vec![[0.0f32; 2]; delay_samples];
    let mut damp = [0.0f32; 2];
    for (i, s) in audio.iter_mut().enumerate() {
        let at = i % delay_samples;
        let out = line[at];
        for c in 0..2 {
            damp[c] += 0.45 * (out[c] - damp[c]);
        }
        let mono = 0.5 * (s[0] + s[1]);
        line[at] = [mono + damp[1] * feedback, damp[0] * feedback];
        s[0] += out[0] * mix;
        s[1] += out[1] * mix;
    }
}

/// A calculated room: eight delay lines feeding each other.
pub fn reverb(audio: &mut Stereo, size: f32, mix: f32, sample_rate: f32) {
    if mix <= 0.0 {
        return;
    }
    let size = size.clamp(0.0, 1.0);
    let seconds = 0.4 + size * size * 5.0;
    audio.resize(audio.len() + (seconds * sample_rate) as usize, [0.0; 2]);

    // Mutually prime lengths avoid a ringing pitch.
    const LENGTHS: [usize; 8] = [1433, 1601, 1867, 2053, 2251, 2399, 2617, 2797];
    let scale = 0.6 + size * 0.9;
    let lengths = LENGTHS.map(|l| (l as f32 * scale) as usize);
    let gains = lengths.map(|l| 10f32.powf(-3.0 * l as f32 / (seconds * sample_rate)));
    let mut lines = lengths.map(|l| vec![0.0f32; l]);
    let mut pos = [0usize; 8];
    let mut damp = [0.0f32; 8];
    let mut pre = vec![[0.0f32; 2]; (0.018 * sample_rate) as usize];
    let mut pre_pos = 0;
    let mut low_cut = [0.0f32; 2];

    for s in audio.iter_mut() {
        let delayed = pre[pre_pos];
        pre[pre_pos] = *s;
        pre_pos = (pre_pos + 1) % pre.len();
        // Keep bass out of the room so the low end stays clear.
        let input: [f32; 2] = std::array::from_fn(|c| {
            low_cut[c] += 0.03 * (delayed[c] - low_cut[c]);
            delayed[c] - low_cut[c]
        });

        let mut out = [0.0f32; 8];
        for i in 0..8 {
            damp[i] += 0.55 * (lines[i][pos[i]] - damp[i]);
            out[i] = damp[i] * gains[i];
        }
        // Hadamard mix: scatters energy without adding any.
        let mut m = out;
        for stride in [1, 2, 4] {
            for i in 0..8 {
                if i & stride == 0 {
                    let (a, b) = (m[i], m[i + stride]);
                    m[i] = a + b;
                    m[i + stride] = a - b;
                }
            }
        }
        for i in 0..8 {
            lines[i][pos[i]] = input[i % 2] + m[i] * (1.0 / 8f32.sqrt());
            pos[i] = (pos[i] + 1) % lengths[i];
        }
        let wet = [
            out[0] - out[2] + out[4] - out[6],
            out[1] - out[3] + out[5] - out[7],
        ];
        for c in 0..2 {
            s[c] += wet[c] * mix * 0.5;
        }
    }
}

/// A reverberant copy an octave up, added to the sound.
pub fn shimmer(audio: &mut Stereo, size: f32, mix: f32, sample_rate: f32) {
    if mix <= 0.0 {
        return;
    }
    // Two read points sweep a short window at double speed, crossfaded.
    const WINDOW: usize = 2400;
    let at = |i: isize, c: usize, audio: &Stereo| {
        usize::try_from(i)
            .ok()
            .and_then(|i| audio.get(i))
            .map_or(0.0, |s| s[c])
    };
    let mut up: Stereo = (0..audio.len())
        .map(|n| {
            std::array::from_fn(|c| {
                (0..2)
                    .map(|half| {
                        let phase = (n + half * WINDOW / 2) % WINDOW;
                        let read = n as isize - (WINDOW - phase) as isize + phase as isize;
                        let gain = (std::f32::consts::PI * phase as f32 / WINDOW as f32).sin();
                        at(read.min(n as isize), c, audio) * gain * gain
                    })
                    .sum()
            })
        })
        .collect();
    let dry = up.clone();
    reverb(&mut up, size, 1.0, sample_rate);
    let extra = up.len().saturating_sub(audio.len());
    audio.resize(audio.len() + extra, [0.0; 2]);
    for (i, (s, w)) in audio.iter_mut().zip(&up).enumerate() {
        let d = dry.get(i).copied().unwrap_or([0.0; 2]);
        for c in 0..2 {
            s[c] += (w[c] - d[c]) * mix;
        }
    }
}

/// Keep peaks under `ceiling`, looking ahead so gain changes are smooth.
pub fn limit(audio: &mut Stereo, ceiling: f32, sample_rate: f32) {
    let look = (0.004 * sample_rate) as usize;
    let release = (-1.0 / (0.08 * sample_rate)).exp();
    // Peaks that fall between samples count too.
    let between = crate::meter::peaks_between(audio);
    let need: Vec<f32> = (0..audio.len())
        .map(|i| {
            let here = audio[i][0].abs().max(audio[i][1].abs());
            let before = if i > 0 { between[i - 1] } else { 0.0 };
            let p = here.max(between[i]).max(before);
            (ceiling / p.max(1e-9)).min(1.0)
        })
        .collect();

    // Lowest gain needed within the lookahead window.
    let mut window = std::collections::VecDeque::new();
    let mut held = vec![1.0f32; audio.len()];
    for i in (0..audio.len()).rev() {
        while window.back().is_some_and(|&j: &usize| need[j] >= need[i]) {
            window.pop_back();
        }
        window.push_back(i);
        while window.front().is_some_and(|&j| j > i + look) {
            window.pop_front();
        }
        held[i] = need[*window.front().unwrap_or(&i)];
    }
    // Ease down across the window, ease back up after.
    let mut released = 1.0f32;
    let mut ring = vec![1.0f32; look.max(1)];
    let mut sum = ring.len() as f32;
    for (i, s) in audio.iter_mut().enumerate() {
        released = held[i].min(1.0 - (1.0 - released) * release);
        let slot = i % ring.len();
        sum += released - ring[slot];
        ring[slot] = released;
        let gain = (sum / ring.len() as f32).min(need[i]);
        s[0] *= gain;
        s[1] *= gain;
    }
}
