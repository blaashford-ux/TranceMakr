//! Plain words turned into control changes.

use analysis::Measures;
use engine::patch::Patch;
use project::{FilterKind, Op, Vowel, Wave};

/// What should measurably happen when a word is applied.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Expect {
    Brighter,
    Darker,
    Longer,
    Shorter,
    SlowerStart,
    FasterStart,
    Wider,
    Narrower,
    Noisier,
    HigherPitch,
    LowerPitch,
    MoreLow,
    LessLow,
    /// A change of character with no single number.
    Different,
}

impl Expect {
    /// Did the measurements move the way the word promises?
    /// `None` for changes of character that no single number captures.
    pub fn met(self, b: &Measures, a: &Measures) -> Option<bool> {
        Some(match self {
            Expect::Brighter => a.brightness_hz > b.brightness_hz * 1.03,
            Expect::Darker => a.brightness_hz < b.brightness_hz * 0.97,
            Expect::Longer => a.seconds > b.seconds * 1.05,
            Expect::Shorter => a.seconds < b.seconds * 0.97,
            Expect::SlowerStart => a.attack_ms > b.attack_ms * 1.2,
            Expect::FasterStart => a.attack_ms < b.attack_ms * 0.85,
            Expect::Wider => a.width > b.width * 1.05,
            Expect::Narrower => a.width < b.width * 0.9,
            Expect::Noisier => a.noisiness > b.noisiness * 1.2,
            Expect::HigherPitch => a.main_hz > b.main_hz * 1.2,
            Expect::LowerPitch => a.main_hz < b.main_hz * 0.85,
            Expect::MoreLow => a.low_share > b.low_share + 0.05,
            Expect::LessLow => a.brightness_hz > b.brightness_hz && a.low_share <= b.low_share,
            Expect::Different => return None,
        })
    }
}

pub struct Word {
    pub name: &'static str,
    pub does: &'static str,
    pub expect: Expect,
}

macro_rules! words {
    ($($name:literal, $expect:ident, $does:literal;)*) => {
        pub const WORDS: &[Word] = &[$(Word { name: $name, does: $does, expect: Expect::$expect }),*];
    };
}

words! {
    "brighter", Brighter, "lets more of the high end through";
    "darker", Darker, "takes high end away";
    "warmer", Darker, "rounds off the highs and adds a little body";
    "colder", Brighter, "thins the body and sharpens the top";
    "muffled", Darker, "as if heard through a wall";
    "underwater", Darker, "very muffled, with a soft wash around it";
    "buzzy", Brighter, "a richer, rasping tone (saw wave)";
    "hollow", Different, "a woody, hollow tone (square wave)";
    "purer", Darker, "back towards a plain sine";
    "gritty", Brighter, "distortion";
    "cleaner", Darker, "less distortion";
    "aggressive", Brighter, "more distortion and a sharper edge";
    "squelchy", Different, "a resonant sweep on each note, like acid basslines";
    "metallic", Brighter, "clanging, bell or cymbal-like overtones";
    "noisier", Noisier, "pushes the tone towards hiss";
    "thicker", Wider, "more slightly out-of-tune copies";
    "wider", Wider, "spreads further left and right";
    "narrower", Narrower, "pulls towards the centre";
    "deeper", MoreLow, "adds a tone an octave below";
    "thinner", LessLow, "removes low end";
    "higher", HigherPitch, "moves the pitch up";
    "lower", LowerPitch, "moves the pitch down";
    "punchier", FasterStart, "hits at once and falls quickly";
    "snappier", FasterStart, "starts faster";
    "softer", SlowerStart, "eases in gently";
    "swell", SlowerStart, "rises slowly into being";
    "longer", Longer, "rings on for longer";
    "shorter", Shorter, "stops sooner";
    "tighter", Shorter, "cuts off cleanly";
    "pluck", Shorter, "a short struck-string shape";
    "spacious", Longer, "puts it in a large space";
    "drier", Shorter, "removes space and echoes";
    "echoey", Longer, "repeats that bounce in time";
    "dreamy", SlowerStart, "slow start, long soft tail and space";
    "stutter", Different, "chops it into fast even pieces";
    "gallop", Different, "chops it into three hits and a gap";
    "offbeat", Different, "chops it so it sounds between the beats";
    "choppier", Different, "deeper gaps in the rhythm";
    "smoother", Different, "removes the chopping";
    "pumping", Different, "ducks on every beat, as if breathing with the kick";
    "steady", Different, "stops the ducking";
    "rising", Different, "pitch climbs over the note";
    "falling", Different, "pitch sinks over the note";
    "dive", Different, "pitch drops very fast, which turns a tone into a kick or zap";
    "backwards", SlowerStart, "plays the sound reversed";
    "talking", Different, "moves between vowels, like a voice saying wow";
    "choir", Different, "many voices singing ahh";
    "strings", SlowerStart, "a bowed string section: several players easing in";
    "harp", Different, "a plucked string, like a harp or koto";
    "screaming", Brighter, "a tearing, synced lead tone";
    "morphing", Different, "the tone changes shape as it plays";
    "glitchy", Different, "the start repeats in a rushing stutter";
    "tape stop", Different, "winds down to a halt, like a record switched off";
    "shimmering", Longer, "a glittering tail an octave up";
}

pub const AMOUNTS: [(&str, f32); 3] = [("a touch", 0.5), ("some", 1.0), ("a lot", 2.0)];

fn amount_of(name: &str) -> Result<f32, String> {
    AMOUNTS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, v)| *v)
        .ok_or_else(|| format!("amount is 'a touch', 'some' or 'a lot', not '{name}'"))
}

/// The control changes that `word` means for a sound currently set up as `p`.
/// `seconds` is how long one note of the sound is held.
pub fn ops(word: &str, amount: &str, p: &Patch, seconds: f32) -> Result<Vec<Op>, String> {
    let k = amount_of(amount)?;
    let octaves = |o: f32| 2f32.powf(o * k);
    let cut = |v: f32| v.clamp(30.0, 20_000.0);

    let (attack, decay, sustain, release) = p.shape;
    let shape = |attack: f32, decay: f32, sustain: f32, release: f32| Op::Shape {
        attack: attack.clamp(0.0, 30.0),
        decay: decay.clamp(0.0, 30.0),
        sustain: sustain.clamp(0.0, 1.0),
        release: release.clamp(0.0, 30.0),
    };
    let (kind, from, to, time, res) =
        p.filter
            .unwrap_or((FilterKind::Low, 20_000.0, 20_000.0, 0.001, 0.1));
    let filter = |kind, from: f32, to: f32, time: f32, resonance: f32| Op::Filter {
        kind,
        from: cut(from),
        to: cut(to),
        time,
        resonance: resonance.clamp(0.0, 0.95),
    };
    let drive = |amount: f32| Op::Drive {
        amount: amount.clamp(0.0, 4.0),
    };
    let copies = |count: u32, cents: f32, width: f32| Op::Copies {
        count: count.clamp(1, 16),
        cents: cents.clamp(0.0, 100.0),
        width: width.clamp(0.0, 1.0),
    };
    let fm = p.fm.unwrap_or((1.414, 0.0, 0.0, 0.0));
    let (bend_from, bend_to, bend_time) = p.pitch.unwrap_or((0.0, 0.0, 0.001));
    let pitch = |from: f32, to: f32, time: f32| Op::Pitch {
        from: from.clamp(-60.0, 60.0),
        to: to.clamp(-60.0, 60.0),
        time: time.clamp(0.001, 60.0),
    };
    let chop = |pattern: &str, depth: f32| Op::Chop {
        pattern: pattern.into(),
        depth: depth.clamp(0.0, 1.0),
        soft: 3.0,
    };
    let (room_size, room_mix) = p.room.unwrap_or((0.5, 0.0));
    let (echo_beats, echo_back, echo_mix) = p.echo.unwrap_or((0.75, 0.35, 0.0));
    // Where the filter effectively sits for a plain source.
    let darker_by = |o: f32| {
        let top = |v: f32| {
            if v >= 19_000.0 {
                (6000.0 * octaves(-o + 1.0)).min(18_000.0)
            } else {
                v * octaves(-o)
            }
        };
        match kind {
            FilterKind::Low => filter(kind, top(from), top(to), time, res),
            _ => filter(kind, from * octaves(-o), to * octaves(-o), time, res),
        }
    };
    let brighter = || {
        let mut out = Vec::new();
        if p.filter.is_some() {
            let o = if kind == FilterKind::Low { 1.0 } else { 0.5 };
            out.push(filter(kind, from * octaves(o), to * octaves(o), time, res));
        }
        // With nothing held back, add harmonics instead.
        if p.wave == Wave::Sine {
            out.push(drive(p.drive + 0.4 * k));
        } else if p.filter.is_none() {
            out.push(Op::LowCut {
                hz: (p.low_cut.max(150.0) * octaves(0.8)).min(8000.0),
            });
        }
        out
    };

    Ok(match word {
        "brighter" => brighter(),
        "darker" => vec![darker_by(1.0)],
        "warmer" => vec![darker_by(0.8), drive(p.drive + 0.05 * k)],
        "colder" => {
            let mut out = brighter();
            out.push(Op::LowCut {
                hz: (p.low_cut.max(150.0) * octaves(0.6)).min(8000.0),
            });
            out
        }
        "muffled" => vec![filter(
            FilterKind::Low,
            900.0 * octaves(-0.7),
            900.0 * octaves(-0.7),
            time,
            0.1,
        )],
        "underwater" => vec![
            filter(
                FilterKind::Low,
                600.0 * octaves(-0.5),
                450.0 * octaves(-0.5),
                seconds.max(0.05),
                0.6,
            ),
            Op::Room {
                size: 0.7,
                mix: (0.25 * k).min(0.8),
            },
        ],
        "buzzy" => vec![Op::Wave { wave: Wave::Saw }],
        "hollow" => vec![Op::Wave { wave: Wave::Square }],
        "purer" => vec![
            Op::Wave { wave: Wave::Sine },
            drive(0.0),
            Op::Fm {
                ratio: 1.0,
                amount: 0.0,
                feedback: 0.0,
                decay: 0.0,
            },
            Op::Ring {
                ratio: 1.0,
                mix: 0.0,
            },
        ],
        "gritty" => vec![drive(p.drive + 0.5 * k)],
        "cleaner" => vec![drive(p.drive - 0.5 * k)],
        "aggressive" => vec![
            drive(p.drive + 0.45 * k),
            Op::LowCut {
                hz: p.low_cut.max(220.0 * k).min(8000.0),
            },
            shape(attack * octaves(-1.0), decay, sustain, release),
        ],
        "squelchy" => vec![
            filter(
                FilterKind::Low,
                3500.0 * octaves(0.4),
                250.0,
                0.18,
                0.55 + 0.2 * k,
            ),
            drive(p.drive + 0.2 * k),
        ],
        "metallic" => vec![
            Op::Fm {
                ratio: 1.414,
                amount: (fm.1 + 3.0 * k).min(40.0),
                feedback: fm.2,
                decay: fm.3,
            },
            Op::Ring {
                ratio: 2.756,
                mix: (0.4 * k).min(1.0),
            },
        ],
        "noisier" => vec![Op::Fm {
            ratio: fm.0,
            amount: (fm.1 + 5.0 * k).min(40.0),
            feedback: (fm.2 + 1.5 * k).min(6.0),
            decay: fm.3,
        }],
        "thicker" => vec![copies(
            p.copies + (3.0 * k).round() as u32,
            p.cents.max(8.0) + 6.0 * k,
            (p.width + 0.3 * k).max(0.4),
        )],
        "wider" => vec![copies(
            p.copies.max(3),
            p.cents.max(8.0) + 4.0 * k,
            p.width + 0.35 * k,
        )],
        "narrower" => {
            let mut out = vec![copies(p.copies, p.cents, p.width * 0.4f32.powf(k))];
            if room_mix > 0.0 {
                out.push(Op::Room {
                    size: room_size,
                    mix: room_mix * 0.6f32.powf(k),
                });
            }
            out
        }
        "deeper" => vec![Op::Sub {
            level: (p.sub + 0.6 * k).min(2.0),
        }],
        "thinner" => vec![Op::LowCut {
            hz: (p.low_cut.max(120.0) * octaves(1.0)).min(8000.0),
        }],
        "higher" | "lower" => {
            let step = if word == "higher" { 1.0 } else { -1.0 } * (12.0 * k).round();
            vec![pitch(bend_from + step, bend_to + step, bend_time)]
        }
        "punchier" => vec![shape(
            0.001,
            decay.max(0.05).min(seconds) * octaves(-0.5),
            sustain * 0.5f32.powf(k),
            release,
        )],
        "snappier" => vec![shape(attack * octaves(-2.0), decay, sustain, release)],
        "softer" => vec![shape(
            (attack.max(0.01)) * octaves(2.0),
            decay,
            sustain,
            release.max(0.05),
        )],
        "swell" => vec![shape(
            (seconds * 0.4 * k).max(attack * 2.0),
            decay,
            sustain.max(0.9),
            release.max(0.2),
        )],
        "longer" => vec![shape(
            attack,
            decay.max(0.1) * octaves(1.0),
            sustain,
            release.max(0.05) * octaves(1.5),
        )],
        "shorter" => vec![shape(
            attack,
            decay * octaves(-1.0),
            sustain * 0.6f32.powf(k),
            release * octaves(-1.0),
        )],
        "tighter" => vec![
            shape(attack, decay * octaves(-0.5), sustain, 0.008),
            Op::Room {
                size: room_size,
                mix: room_mix * 0.5f32.powf(k),
            },
        ],
        "pluck" => vec![
            shape(0.002, 0.18 * octaves(-0.3), 0.0, 0.08),
            filter(FilterKind::Low, 7000.0, 700.0, 0.14, 0.35),
        ],
        "spacious" => vec![Op::Room {
            size: (room_size.max(0.5) + 0.15 * k).min(1.0),
            mix: (room_mix + 0.2 * k).min(0.8),
        }],
        "drier" => vec![
            Op::Room {
                size: (room_size - 0.25 * k).max(0.0),
                mix: (room_mix - 0.25 * k).max(0.0),
            },
            Op::Echo {
                beats: echo_beats,
                feedback: echo_back,
                mix: (echo_mix - 0.25 * k).max(0.0),
            },
        ],
        "echoey" => vec![Op::Echo {
            beats: echo_beats,
            feedback: (echo_back + 0.1 * k).min(0.85),
            mix: (echo_mix + 0.25 * k).min(0.8),
        }],
        "dreamy" => vec![
            shape(
                attack.max(0.08) * octaves(1.0),
                decay,
                sustain.max(0.7),
                release.max(0.4) * octaves(1.0),
            ),
            Op::Room {
                size: 0.85,
                mix: (room_mix + 0.25 * k).min(0.8),
            },
        ],
        "talking" => vec![
            Op::Vowel {
                from: Vowel::U,
                to: Vowel::A,
                time: (seconds * 0.6).max(0.05),
                mix: (0.6 + 0.3 * k).min(1.0),
            },
            Op::Wave { wave: Wave::Saw },
        ],
        "choir" => vec![
            Op::Wave { wave: Wave::Saw },
            copies(p.copies.max(5), p.cents.max(14.0), p.width.max(0.7)),
            Op::Vowel {
                from: Vowel::A,
                to: Vowel::A,
                time: 0.1,
                mix: (0.7 + 0.2 * k).min(1.0),
            },
            shape(
                attack.max(0.1) * octaves(0.5),
                decay,
                sustain.max(0.85),
                release.max(0.3),
            ),
        ],
        "strings" => vec![
            Op::Wave { wave: Wave::Saw },
            copies(p.copies.max(6), p.cents.max(16.0), p.width.max(0.8)),
            shape(
                attack.max(0.06) * octaves(1.5),
                decay,
                sustain.max(0.85),
                release.max(0.3),
            ),
            filter(FilterKind::Low, 6000.0, 6000.0, 0.001, 0.05),
        ],
        "harp" => vec![
            Op::Strings {
                mix: 1.0,
                decay: (1.2 * octaves(0.6)).min(12.0),
                brightness: 0.6,
            },
            shape(0.001, decay, 1.0, release.max(0.2)),
        ],
        "screaming" => vec![
            Op::Wave { wave: Wave::Saw },
            Op::Sync {
                from: (2.0 * octaves(0.5)).min(16.0),
                to: (4.0 * octaves(0.5)).min(16.0),
                time: seconds.clamp(0.05, 60.0),
            },
            drive(p.drive + 0.25 * k),
        ],
        "morphing" => vec![Op::Morph {
            from: 0.0,
            to: (1.5 * octaves(0.5)).min(3.0),
            time: seconds.clamp(0.05, 60.0),
        }],
        "glitchy" => vec![Op::Stutter {
            size: (seconds / 8.0).clamp(0.01, 2.0),
            count: (4.0 * octaves(0.6)).round().clamp(2.0, 32.0) as u32,
            rush: 0.15,
        }],
        "tape stop" => vec![Op::TapeStop {
            time: (seconds * 0.4 * k).clamp(0.05, 10.0),
        }],
        "shimmering" => vec![Op::Shimmer {
            size: 0.8,
            mix: (0.35 * k).min(1.0),
        }],
        "stutter" => vec![chop("x.x.x.x.x.x.x.x.", 0.6 + 0.2 * k)],
        "gallop" => vec![chop("x.xxx.xxx.xxx.xx", 0.6 + 0.2 * k)],
        "offbeat" => vec![chop("..x...x...x...x.", 0.6 + 0.2 * k)],
        "choppier" => match &p.chop {
            Some((steps, depth, _)) => {
                let pattern: String = steps
                    .iter()
                    .map(|&s| if s > 0.5 { 'x' } else { '.' })
                    .collect();
                vec![chop(&pattern, depth + 0.2 * k)]
            }
            None => vec![chop("x.x.x.x.x.x.x.x.", 0.5 + 0.2 * k)],
        },
        "smoother" => vec![chop("x", 0.0)],
        "pumping" => vec![Op::Pump {
            depth: (p.pump + 0.4 * k).min(1.0),
        }],
        "steady" => vec![Op::Pump { depth: 0.0 }],
        "rising" => vec![pitch(bend_to, bend_to + 12.0 * k, seconds)],
        "falling" => vec![pitch(bend_to, bend_to - 12.0 * k, seconds)],
        "dive" => vec![pitch(bend_to + (24.0 * k).min(48.0), bend_to, 0.11)],
        "backwards" => vec![Op::Reverse],
        other => {
            return Err(format!(
                "'{other}' is not in the dictionary; use set_controls for it"
            ))
        }
    })
}
