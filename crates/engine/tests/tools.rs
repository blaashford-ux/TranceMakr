//! The wider sound tools: tuned, the right length, and safe at their extremes.

use engine::{single, SAMPLE_RATE};
use project::{Op, Project, Sound, Step, Vowel};

fn sound(note: &str, ops: &[Op]) -> Vec<[f32; 2]> {
    ops.iter().for_each(|o| o.check().unwrap());
    let project = Project {
        version: 1,
        name: "t".into(),
        bpm: 138.0,
        key: "A minor".into(),
        bars: 4,
        sections: vec![],
        master: Default::default(),
        sounds: vec![Sound {
            name: "s".into(),
            from: None,
            note: note.into(),
            beats: 2.0,
            off: vec![],
            steps: vec![Step {
                say: "x".into(),
                ops: ops.to_vec(),
            }],
        }],
        tracks: vec![],
    };
    single(&project, "s").unwrap()
}

fn healthy(audio: &[[f32; 2]], what: &str) {
    let peak = audio.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(
        audio.iter().flatten().all(|v| v.is_finite()) && peak > 0.01 && peak < 8.0,
        "{what}: peak {peak}"
    );
}

/// The delay at which the wave best matches itself, as a frequency.
fn pitch(audio: &[[f32; 2]]) -> f32 {
    let part = &audio[4800..24_000];
    let score = |lag: usize| {
        part.windows(lag + 1)
            .map(|w| w[0][0] * w[lag][0])
            .sum::<f32>()
    };
    // Up to 1500 Hz down to 80 Hz; the first strong match is the period.
    let scores: Vec<f32> = (32..=600).map(score).collect();
    let best = scores.iter().copied().fold(0.0, f32::max);
    let mut i = scores.iter().position(|&v| v > best * 0.85).unwrap();
    while i + 1 < scores.len() && scores[i + 1] > scores[i] {
        i += 1;
    }
    SAMPLE_RATE as f32 / (i + 32) as f32
}

#[test]
fn a_plucked_string_is_in_tune_and_dies_away() {
    for (note, hz) in [("A2", 110.0), ("A4", 440.0)] {
        let audio = sound(
            note,
            &[Op::Strings {
                mix: 1.0,
                decay: 2.0,
                brightness: 0.0,
            }],
        );
        healthy(&audio, note);
        let got = pitch(&audio);
        assert!((got / hz - 1.0).abs() < 0.02, "{note}: {got} Hz");
        let energy = |a: &[[f32; 2]]| a.iter().map(|s| s[0] * s[0]).sum::<f32>();
        assert!(energy(&audio[24_000..30_000]) < energy(&audio[..6000]));
    }
}

#[test]
fn stutter_and_tape_stop_change_the_length_as_promised() {
    let plain = sound("A3", &[]).len();
    let stuttered = sound(
        "A3",
        &[Op::Stutter {
            size: 0.1,
            count: 4,
            rush: 0.0,
        }],
    );
    assert_eq!(stuttered.len(), plain + 3 * 4800);
    let stopped = sound("A3", &[Op::TapeStop { time: 0.25 }]);
    assert_eq!(stopped.len(), plain + 12_000);
    assert!(stopped.last().unwrap()[0].abs() < 0.01);
}

#[test]
fn every_new_tool_stays_safe_at_its_extremes() {
    let cases = [
        Op::Morph {
            from: 0.0,
            to: 3.0,
            time: 0.0,
        },
        Op::Sync {
            from: 1.0,
            to: 16.0,
            time: 0.5,
        },
        Op::Strings {
            mix: 1.0,
            decay: 30.0,
            brightness: 1.0,
        },
        Op::Vowel {
            from: Vowel::I,
            to: Vowel::U,
            time: 0.0,
            mix: 1.0,
        },
        Op::Shimmer {
            size: 1.0,
            mix: 1.0,
        },
        Op::Stutter {
            size: 2.0,
            count: 32,
            rush: 0.5,
        },
        Op::TapeStop { time: 10.0 },
    ];
    for op in &cases {
        for note in ["A0", "A3", "C8"] {
            healthy(&sound(note, std::slice::from_ref(op)), &format!("{op:?}"));
        }
    }
    let all = sound("A3", &cases);
    healthy(&all, "everything at once");
}
