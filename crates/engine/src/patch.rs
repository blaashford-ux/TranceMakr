//! The settings a sound ends up with after all its steps.

use project::{Block, FilterKind, Op, Project, Vowel, Wave};

#[derive(Clone, Debug)]
pub struct Patch {
    pub wave: Wave,
    pub copies: u32,
    pub cents: f32,
    pub width: f32,
    pub sub: f32,
    pub fm: Option<(f32, f32, f32, f32)>,
    pub ring: Option<(f32, f32)>,
    pub pitch: Option<(f32, f32, f32)>,
    pub shape: (f32, f32, f32, f32),
    pub bursts: (u32, f32),
    pub drive: f32,
    pub filter: Option<(FilterKind, f32, f32, f32, f32)>,
    pub low_cut: f32,
    pub chop: Option<(Vec<f32>, f32, f32)>,
    pub pump: f32,
    pub echo: Option<(f32, f32, f32)>,
    pub room: Option<(f32, f32)>,
    pub morph: Option<(f32, f32, f32)>,
    pub sync: Option<(f32, f32, f32)>,
    /// Blend, ring time and brightness of a plucked string.
    pub string: Option<(f32, f32, f32)>,
    pub vowel: Option<(Vowel, Vowel, f32, f32)>,
    pub shimmer: Option<(f32, f32)>,
    /// The vocoder's other sound, and how much of the effect.
    pub vocode: Option<(String, f32)>,
    /// That sound's settings and note, filled in by `of`.
    pub modulator: Option<Box<(Patch, f32)>>,
    /// Edits to the frozen audio, applied in order.
    pub frozen: Vec<Op>,
}

impl Default for Patch {
    /// A plain sine with just enough fade to avoid clicks.
    fn default() -> Self {
        Self {
            wave: Wave::Sine,
            copies: 1,
            cents: 0.0,
            width: 0.0,
            sub: 0.0,
            fm: None,
            ring: None,
            pitch: None,
            shape: (0.005, 0.0, 1.0, 0.02),
            bursts: (1, 0.0),
            drive: 0.0,
            filter: None,
            low_cut: 0.0,
            chop: None,
            pump: 0.0,
            echo: None,
            room: None,
            morph: None,
            sync: None,
            string: None,
            vowel: None,
            shimmer: None,
            vocode: None,
            modulator: None,
            frozen: Vec::new(),
        }
    }
}

impl Patch {
    pub fn apply(&mut self, op: &Op) {
        match *op {
            Op::Wave { wave } => self.wave = wave,
            Op::Copies {
                count,
                cents,
                width,
            } => {
                self.copies = count.clamp(1, 16);
                self.cents = cents;
                self.width = width.clamp(0.0, 1.0);
            }
            Op::Sub { level } => self.sub = level,
            Op::Fm {
                ratio,
                amount,
                feedback,
                decay,
            } => {
                self.fm =
                    (amount != 0.0 || feedback != 0.0).then_some((ratio, amount, feedback, decay));
            }
            Op::Ring { ratio, mix } => self.ring = (mix > 0.0).then_some((ratio, mix)),
            Op::Pitch { from, to, time } => {
                self.pitch = (from != 0.0 || to != 0.0).then_some((from, to, time));
            }
            Op::Shape {
                attack,
                decay,
                sustain,
                release,
            } => {
                self.shape = (attack, decay, sustain.clamp(0.0, 1.0), release);
            }
            Op::Bursts { count, gap } => self.bursts = (count.clamp(1, 16), gap),
            Op::Drive { amount } => self.drive = amount.max(0.0),
            Op::Filter {
                kind,
                from,
                to,
                time,
                resonance,
            } => {
                // A low-pass left fully open does nothing, so it is no filter.
                let open = kind == FilterKind::Low && from >= 20_000.0 && to >= 20_000.0;
                self.filter = (!open).then_some((kind, from, to, time, resonance));
            }
            Op::LowCut { hz } => self.low_cut = hz,
            Op::Chop {
                ref pattern,
                depth,
                soft,
            } => {
                let steps = pattern
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .map(|c| if c == 'x' { 1.0 } else { 0.0 })
                    .collect();
                self.chop = (depth > 0.0).then_some((steps, depth.min(1.0), soft));
            }
            Op::Pump { depth } => self.pump = depth.clamp(0.0, 1.0),
            Op::Echo {
                beats,
                feedback,
                mix,
            } => self.echo = (mix > 0.0).then_some((beats, feedback, mix)),
            Op::Room { size, mix } => self.room = (mix > 0.0).then_some((size, mix)),
            // Frozen edits are settings like any other: flipping twice is forwards,
            // and a new speed or slice replaces the old one.
            Op::Reverse => match self.frozen.iter().position(|o| matches!(o, Op::Reverse)) {
                Some(i) => {
                    self.frozen.remove(i);
                }
                None => self.frozen.push(Op::Reverse),
            },
            Op::Morph { from, to, time } => {
                self.morph = (from > 0.0 || to > 0.0).then_some((from, to, time));
            }
            Op::Sync { from, to, time } => {
                self.sync = (from > 1.0 || to > 1.0).then_some((from, to, time));
            }
            Op::Strings {
                mix,
                decay,
                brightness,
            } => self.string = (mix > 0.0).then_some((mix, decay, brightness)),
            Op::Vowel {
                from,
                to,
                time,
                mix,
            } => self.vowel = (mix > 0.0).then_some((from, to, time, mix)),
            Op::Vocode { ref with, mix } => {
                self.vocode = (mix > 0.0 && !with.is_empty()).then(|| (with.clone(), mix));
            }
            Op::Shimmer { size, mix } => self.shimmer = (mix > 0.0).then_some((size, mix)),
            Op::Stutter { count, .. } => {
                self.frozen.retain(|o| !matches!(o, Op::Stutter { .. }));
                if count > 1 {
                    self.frozen.push(op.clone());
                }
            }
            Op::TapeStop { time } => {
                self.frozen.retain(|o| !matches!(o, Op::TapeStop { .. }));
                if time > 0.0 {
                    self.frozen.push(op.clone());
                }
            }
            Op::Speed { semitones } => {
                self.frozen.retain(|o| !matches!(o, Op::Speed { .. }));
                if semitones != 0.0 {
                    self.frozen.push(op.clone());
                }
            }
            Op::Slice { start, end } => {
                self.frozen.retain(|o| !matches!(o, Op::Slice { .. }));
                if start > 0.0 || end < 1.0 {
                    self.frozen.push(op.clone());
                }
            }
        }
    }

    /// The patch for `name`, stopping after `steps` of its own steps if given.
    pub fn of(project: &Project, name: &str, steps: Option<usize>) -> Result<Self, String> {
        let mut patch = Self::alone(project, name, steps)?;
        if let Some((with, _)) = &patch.vocode {
            // The other sound is taken as it is, without a vocoder of its own.
            let other = Self::alone(project, with, None)?;
            let note = project::note_number(&project.sound(with)?.note)?;
            patch.modulator = Some(Box::new((other, note)));
        }
        Ok(patch)
    }

    fn alone(project: &Project, name: &str, steps: Option<usize>) -> Result<Self, String> {
        let chain = project.lineage(name)?;
        let mut patch = Self::default();
        for (i, sound) in chain.iter().enumerate() {
            let own = i + 1 == chain.len();
            let take = steps.filter(|_| own).unwrap_or(usize::MAX);
            for step in sound.steps.iter().take(take) {
                step.ops.iter().for_each(|op| patch.apply(op));
            }
        }
        if let Some(sound) = chain.last() {
            sound.off.iter().for_each(|&block| patch.switch_off(block));
        }
        Ok(patch)
    }

    fn switch_off(&mut self, block: Block) {
        let plain = Self::default();
        match block {
            Block::Start => {
                (self.wave, self.copies, self.cents, self.width) = (plain.wave, 1, 0.0, 0.0);
                (self.sub, self.fm, self.ring, self.pitch) = (0.0, None, None, None);
                (self.morph, self.sync, self.string) = (None, None, None);
            }
            Block::Shape => (self.shape, self.bursts) = (plain.shape, plain.bursts),
            Block::Chop => (self.chop, self.pump) = (None, 0.0),
            Block::Colour => {
                (self.drive, self.filter, self.low_cut, self.vowel) = (0.0, None, 0.0, None);
                (self.vocode, self.modulator) = (None, None);
            }
            Block::Space => (self.echo, self.room, self.shimmer) = (None, None, None),
            Block::Captured => self.frozen.clear(),
        }
    }

    pub fn reversed(&self) -> bool {
        self.frozen.iter().any(|o| matches!(o, Op::Reverse))
    }

    /// Every setting as it stands, including those not in use, for hand editing.
    pub fn settings(&self) -> Vec<Op> {
        let fm = self.fm.unwrap_or((1.41, 0.0, 0.0, 0.0));
        let ring = self.ring.unwrap_or((2.76, 0.0));
        let pitch = self.pitch.unwrap_or((0.0, 0.0, 0.1));
        let (attack, decay, sustain, release) = self.shape;
        let filter = self
            .filter
            .unwrap_or((FilterKind::Low, 20_000.0, 20_000.0, 0.0, 0.1));
        let echo = self.echo.unwrap_or((0.75, 0.35, 0.0));
        let room = self.room.unwrap_or((0.5, 0.0));
        let (pattern, depth, soft) = match &self.chop {
            Some((steps, depth, soft)) => (
                steps
                    .iter()
                    .map(|&s| if s > 0.5 { 'x' } else { '.' })
                    .collect(),
                *depth,
                *soft,
            ),
            None => ("x.xxx.xxx.xxx.xx".to_string(), 0.0, 3.0),
        };
        let speed = self.frozen.iter().find_map(|o| match o {
            Op::Speed { semitones } => Some(*semitones),
            _ => None,
        });
        let slice = self.frozen.iter().find_map(|o| match o {
            Op::Slice { start, end } => Some((*start, *end)),
            _ => None,
        });
        let (start, end) = slice.unwrap_or((0.0, 1.0));
        let morph = self.morph.unwrap_or((0.0, 0.0, 0.5));
        let sync = self.sync.unwrap_or((1.0, 1.0, 0.5));
        let string = self.string.unwrap_or((0.0, 1.5, 0.6));
        let vowel = self.vowel.unwrap_or((Vowel::A, Vowel::O, 0.5, 0.0));
        let shimmer = self.shimmer.unwrap_or((0.7, 0.0));
        let vocode = self.vocode.clone().unwrap_or_default();
        let stutter = self.frozen.iter().find_map(|o| match o {
            Op::Stutter { size, count, rush } => Some((*size, *count, *rush)),
            _ => None,
        });
        let stutter = stutter.unwrap_or((0.1, 1, 0.0));
        let stop = self.frozen.iter().find_map(|o| match o {
            Op::TapeStop { time } => Some(*time),
            _ => None,
        });
        vec![
            Op::Wave { wave: self.wave },
            Op::Copies {
                count: self.copies,
                cents: self.cents,
                width: self.width,
            },
            Op::Sub { level: self.sub },
            Op::Fm {
                ratio: fm.0,
                amount: fm.1,
                feedback: fm.2,
                decay: fm.3,
            },
            Op::Ring {
                ratio: ring.0,
                mix: ring.1,
            },
            Op::Pitch {
                from: pitch.0,
                to: pitch.1,
                time: pitch.2,
            },
            Op::Shape {
                attack,
                decay,
                sustain,
                release,
            },
            Op::Bursts {
                count: self.bursts.0,
                gap: self.bursts.1,
            },
            Op::Chop {
                pattern,
                depth,
                soft,
            },
            Op::Pump { depth: self.pump },
            Op::Drive { amount: self.drive },
            Op::Filter {
                kind: filter.0,
                from: filter.1,
                to: filter.2,
                time: filter.3,
                resonance: filter.4,
            },
            Op::LowCut { hz: self.low_cut },
            Op::Echo {
                beats: echo.0,
                feedback: echo.1,
                mix: echo.2,
            },
            Op::Room {
                size: room.0,
                mix: room.1,
            },
            Op::Speed {
                semitones: speed.unwrap_or(0.0),
            },
            Op::Slice { start, end },
            Op::Morph {
                from: morph.0,
                to: morph.1,
                time: morph.2,
            },
            Op::Sync {
                from: sync.0,
                to: sync.1,
                time: sync.2,
            },
            Op::Strings {
                mix: string.0,
                decay: string.1,
                brightness: string.2,
            },
            Op::Vowel {
                from: vowel.0,
                to: vowel.1,
                time: vowel.2,
                mix: vowel.3,
            },
            Op::Vocode {
                with: vocode.0,
                mix: vocode.1,
            },
            Op::Shimmer {
                size: shimmer.0,
                mix: shimmer.1,
            },
            Op::Stutter {
                size: stutter.0,
                count: stutter.1,
                rush: stutter.2,
            },
            Op::TapeStop {
                time: stop.unwrap_or(0.0),
            },
        ]
    }
}
