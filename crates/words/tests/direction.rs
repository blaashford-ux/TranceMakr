//! Every word must move its measurement the way its name says.

use analysis::{measure, Measures};
use engine::patch::Patch;
use project::{Op, Project, Sound, Step, Wave};
use words::{ops, WORDS};

fn project(base: &[Op]) -> Project {
    Project {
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
            note: "A3".into(),
            beats: 2.0,
            off: vec![],
            steps: vec![Step {
                say: "base".into(),
                ops: base.to_vec(),
            }],
        }],
        tracks: vec![],
    }
}

/// A sound with something of everything, so every word has something to change.
fn base_for(word: &str) -> Vec<Op> {
    let mut base = vec![
        Op::Wave { wave: Wave::Saw },
        Op::Copies {
            count: 3,
            cents: 12.0,
            width: 0.5,
        },
        Op::Shape {
            attack: 0.02,
            decay: 0.3,
            sustain: 0.6,
            release: 0.2,
        },
        Op::Drive { amount: 0.6 },
    ];
    match word {
        "buzzy" => base[0] = Op::Wave { wave: Wave::Sine },
        "noisier" | "metallic" | "gritty" => {
            base = vec![Op::Shape {
                attack: 0.02,
                decay: 0.3,
                sustain: 0.6,
                release: 0.2,
            }]
        }
        "drier" => base.push(Op::Room {
            size: 0.8,
            mix: 0.5,
        }),
        "smoother" => base.push(Op::Chop {
            pattern: "x.".into(),
            depth: 1.0,
            soft: 2.0,
        }),
        "steady" => base.push(Op::Pump { depth: 0.8 }),
        _ => {}
    }
    base
}

fn measured(p: &Project) -> (Vec<[f32; 2]>, Measures) {
    let audio = engine::single(p, "s").unwrap();
    let m = measure(&audio, engine::SAMPLE_RATE);
    (audio, m)
}

#[test]
fn every_word_moves_the_right_way() {
    let mut wrong = Vec::new();
    for word in WORDS {
        for amount in ["some", "a lot"] {
            let mut p = project(&base_for(word.name));
            let (before_audio, b) = measured(&p);
            let patch = Patch::of(&p, "s", None).unwrap();
            let new = ops(word.name, amount, &patch, 2.0 * 60.0 / 138.0).unwrap();
            new.iter()
                .for_each(|o| o.check().unwrap_or_else(|e| panic!("{}: {e}", word.name)));
            p.sounds[0].steps.push(Step {
                say: word.name.into(),
                ops: new,
            });
            let (after_audio, a) = measured(&p);
            let ok = word
                .expect
                .met(&b, &a)
                .unwrap_or(after_audio != before_audio);
            if !ok {
                wrong.push(format!("{} ({amount}): {b:?}\n      -> {a:?}", word.name));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn unknown_words_and_amounts_are_explained() {
    let p = Patch::default();
    assert!(ops("sparkly", "some", &p, 1.0)
        .unwrap_err()
        .contains("set_controls"));
    assert!(ops("warmer", "loads", &p, 1.0)
        .unwrap_err()
        .contains("a touch"));
    assert!(WORDS.len() >= 40);
}
