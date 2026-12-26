//! A small lossless FLAC writer: 24-bit stereo at 48 kHz, fixed predictors and
//! Rice coding (RFC 9639).

const BLOCK: usize = 4096;

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    held: u64,
    count: u32,
}

impl Bits {
    /// Append the low `n` bits of `value` (n up to 32).
    fn put(&mut self, value: u32, n: u32) {
        let mask = (1u64 << n) - 1;
        self.held = (self.held << n) | (u64::from(value) & mask);
        self.count += n;
        while self.count >= 8 {
            self.count -= 8;
            self.out.push((self.held >> self.count) as u8);
        }
    }
    fn unary(&mut self, mut zeros: u32) {
        while zeros >= 32 {
            self.put(0, 32);
            zeros -= 32;
        }
        self.put(1, zeros + 1);
    }
    fn align(&mut self) {
        if self.count > 0 {
            self.put(0, 8 - self.count);
        }
    }
}

fn crc(data: &[u8], width: u32, poly: u32) -> u32 {
    let top = 1 << (width - 1);
    data.iter().fold(0u32, |mut crc, &byte| {
        crc ^= u32::from(byte) << (width - 8);
        for _ in 0..8 {
            crc = (crc << 1) ^ if crc & top != 0 { poly } else { 0 };
        }
        crc & ((1 << width) - 1)
    })
}

/// What is left after predicting each sample from the `order` before it.
fn residual(samples: &[i32], order: usize) -> Vec<i32> {
    let mut r = samples.to_vec();
    for _ in 0..order {
        for i in (1..r.len()).rev() {
            r[i] -= r[i - 1];
        }
    }
    r.split_off(order.min(r.len()))
}

fn zigzag(v: i32) -> u32 {
    ((v << 1) ^ (v >> 31)) as u32
}

fn subframe(bits: &mut Bits, samples: &[i32]) {
    let order = (0..=4.min(samples.len() - 1))
        .min_by_key(|&o| {
            residual(samples, o)
                .iter()
                .map(|&v| u64::from(v.unsigned_abs()))
                .sum::<u64>()
        })
        .unwrap_or(0);
    let coded: Vec<u32> = residual(samples, order).into_iter().map(zigzag).collect();
    let mean = coded.iter().map(|&v| u64::from(v)).sum::<u64>() / coded.len().max(1) as u64;
    let k = (63 - mean.max(1).leading_zeros()).min(30);
    let size: u64 = coded
        .iter()
        .map(|&v| u64::from(v >> k) + 1 + u64::from(k))
        .sum();
    if size >= samples.len() as u64 * 24 {
        bits.put(0b0000_0010, 8); // stored as is
        samples.iter().for_each(|&s| bits.put(s as u32, 24));
        return;
    }
    bits.put((0b001000 | order as u32) << 1, 8);
    samples[..order]
        .iter()
        .for_each(|&s| bits.put(s as u32, 24));
    bits.put(0b01, 2); // Rice with 5-bit parameters
    bits.put(0, 4); // one partition
    bits.put(k, 5);
    for v in coded {
        bits.unary(v >> k);
        if k > 0 {
            bits.put(v, k);
        }
    }
}

pub fn encode(audio: &[[i32; 2]]) -> Vec<u8> {
    let mut bits = Bits::default();
    bits.out.extend_from_slice(b"fLaC");
    bits.put(0x80, 8); // the only metadata block: stream information
    bits.put(34, 24);
    bits.put(BLOCK as u32, 16);
    bits.put(BLOCK as u32, 16);
    bits.put(0, 24);
    bits.put(0, 24);
    bits.put(48_000, 20);
    bits.put(1, 3);
    bits.put(23, 5);
    bits.put((audio.len() as u64 >> 32) as u32, 4);
    bits.put(audio.len() as u32, 32);
    (0..4).for_each(|_| bits.put(0, 32)); // checksum not given

    for (number, block) in audio.chunks(BLOCK).enumerate() {
        let start = bits.out.len();
        bits.put(0xFFF8, 16);
        bits.put(if block.len() == BLOCK { 0b1100 } else { 0b0111 }, 4);
        bits.put(0b1010, 4); // 48 kHz
        bits.put(0b0001, 4); // two channels, each on its own
        bits.put(0b1100, 4); // 24 bits
        frame_number(&mut bits, number as u32);
        if block.len() != BLOCK {
            bits.put(block.len() as u32 - 1, 16);
        }
        let header = crc(&bits.out[start..], 8, 0x07);
        bits.put(header, 8);
        for c in 0..2 {
            subframe(&mut bits, &block.iter().map(|s| s[c]).collect::<Vec<_>>());
        }
        bits.align();
        let whole = crc(&bits.out[start..], 16, 0x8005);
        bits.put(whole, 16);
    }
    bits.out
}

/// The frame number, packed the way UTF-8 packs characters.
fn frame_number(bits: &mut Bits, n: u32) {
    if n < 0x80 {
        return bits.put(n, 8);
    }
    let mut extra = 1;
    while extra < 5 && n >= 1 << (6 * extra + 6 - extra) {
        extra += 1;
    }
    bits.put((0xFF << (7 - extra)) | (n >> (6 * extra)), 8);
    for i in (0..extra).rev() {
        bits.put(0x80 | ((n >> (6 * i)) & 0x3F), 8);
    }
}
