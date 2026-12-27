//! The track's notes as a standard MIDI file, for other music software.

use project::{note_number, Project};

/// Ticks per sixteenth note; 480 per beat.
const STEP: f32 = 120.0;

fn length(out: &mut Vec<u8>, mut n: u32) {
    let mut bytes = vec![(n & 0x7F) as u8];
    while n >= 0x80 {
        n >>= 7;
        bytes.push((n & 0x7F) as u8 | 0x80);
    }
    out.extend(bytes.iter().rev());
}

fn chunk(out: &mut Vec<u8>, name: &str, mut events: Vec<(u32, Vec<u8>)>) {
    events.sort_by_key(|e| (e.0, e.1[0] & 0xF0 != 0x80));
    let mut data = Vec::new();
    let mut now = 0;
    length(&mut data, 0);
    data.extend([0xFF, 0x03]);
    length(&mut data, name.len() as u32);
    data.extend(name.as_bytes());
    for (at, event) in events {
        length(&mut data, at - now);
        now = at;
        data.extend(event);
    }
    data.extend([0, 0xFF, 0x2F, 0]);
    out.extend(b"MTrk");
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(data);
}

pub fn encode(project: &Project) -> Vec<u8> {
    let mut out = b"MThd\0\0\0\x06\0\x01".to_vec();
    out.extend((project.tracks.len() as u16 + 1).to_be_bytes());
    out.extend(480u16.to_be_bytes());

    // Tempo, and a marker at each section.
    let micros = (60_000_000.0 / project.bpm) as u32;
    let [_, a, b, c] = micros.to_be_bytes();
    let mut head = vec![(0, vec![0xFF, 0x51, 3, a, b, c])];
    for s in &project.sections {
        if let Some((first, _)) = project.span(&s.name) {
            let mut marker = vec![0xFF, 0x06];
            length(&mut marker, s.name.len() as u32);
            marker.extend(s.name.as_bytes());
            head.push(((first - 1) * 16 * STEP as u32, marker));
        }
    }
    chunk(&mut out, &project.name, head);

    for (i, track) in project.tracks.iter().enumerate() {
        // Channel 10 is kept for drum kits, so it is skipped.
        let channel = (i % 15) as u8 + u8::from(i % 15 >= 9);
        let mut events = Vec::new();
        for part in &track.parts {
            let Some((first, last)) = project.part_bars(part) else {
                continue;
            };
            let end = (last * 16) as f32;
            let mut bar = first;
            while bar <= last {
                for (at, long, note, strength) in &part.notes {
                    let at = ((bar - 1) * 16) as f32 + at;
                    let Ok(pitch) = note_number(note) else {
                        continue;
                    };
                    if at >= end {
                        continue;
                    }
                    let pitch = (pitch as i32).clamp(0, 127) as u8;
                    let velocity = (strength * 127.0).round().clamp(1.0, 127.0) as u8;
                    let on = (at * STEP) as u32;
                    let off = ((at + long).min(end) * STEP) as u32;
                    events.push((on, vec![0x90 | channel, pitch, velocity]));
                    events.push((off.max(on + 1), vec![0x80 | channel, pitch, 0]));
                }
                bar += part.every;
            }
        }
        chunk(&mut out, &track.sound, events);
    }
    out
}
