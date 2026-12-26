//! The settings a sound ends up with after all its steps.

use project::{FilterKind, Op, Project, Wave};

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
                self.filter = Some((kind, from, to, time, resonance));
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
            Op::Reverse | Op::Speed { .. } | Op::Slice { .. } => self.frozen.push(op.clone()),
        }
    }

    /// The patch for `name`, stopping after `steps` of its own steps if given.
    pub fn of(project: &Project, name: &str, steps: Option<usize>) -> Result<Self, String> {
        let chain = project.lineage(name)?;
        let mut patch = Self::default();
        for (i, sound) in chain.iter().enumerate() {
            let own = i + 1 == chain.len();
            let take = steps.filter(|_| own).unwrap_or(usize::MAX);
            for step in sound.steps.iter().take(take) {
                step.ops.iter().for_each(|op| patch.apply(op));
            }
        }
        Ok(patch)
    }
}
