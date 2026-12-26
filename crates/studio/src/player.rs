//! Playback. `Mixer::fill` runs on the sound card's thread and must never
//! allocate, lock or free memory.

use dsp::Stereo;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Where finished audio goes.
pub trait Output: Send {
    fn play(&mut self, audio: Stereo, looping: bool);
    fn stop(&mut self);
    fn is_playing(&self) -> bool;
}

/// Used when there is no sound card (and in tests).
#[derive(Default)]
pub struct Silent {
    pub played: usize,
}

impl Output for Silent {
    fn play(&mut self, _: Stereo, _: bool) {
        self.played += 1;
    }
    fn stop(&mut self) {}
    fn is_playing(&self) -> bool {
        false
    }
}

/// Samples taken to fade between one sound and the next.
const FADE: usize = 480;

type Audio = Arc<Stereo>;

enum Message {
    Play(Audio, bool),
    Stop,
}

struct Voice {
    audio: Audio,
    at: usize,
    looping: bool,
}

pub struct Control {
    send: rtrb::Producer<Message>,
    finished: rtrb::Consumer<Audio>,
    sample_rate: u32,
    playing: Arc<AtomicBool>,
}

pub struct Mixer {
    receive: rtrb::Consumer<Message>,
    finished: rtrb::Producer<Audio>,
    current: Option<Voice>,
    leaving: Option<(Voice, usize)>,
    playing: Arc<AtomicBool>,
}

/// A connected pair: one for the app, one for the sound card.
pub fn channel(sample_rate: u32) -> (Control, Mixer) {
    let (send, receive) = rtrb::RingBuffer::new(32);
    let (done_send, done_receive) = rtrb::RingBuffer::new(64);
    let playing = Arc::new(AtomicBool::new(false));
    (
        Control {
            send,
            finished: done_receive,
            sample_rate,
            playing: playing.clone(),
        },
        Mixer {
            receive,
            finished: done_send,
            current: None,
            leaving: None,
            playing,
        },
    )
}

impl Control {
    /// Free audio the mixer has finished with, here rather than on its thread.
    fn tidy(&mut self) {
        while self.finished.pop().is_ok() {}
    }
}

impl Output for Control {
    fn play(&mut self, audio: Stereo, looping: bool) {
        self.tidy();
        let audio = if self.sample_rate == engine::SAMPLE_RATE {
            audio
        } else {
            let ratio = engine::SAMPLE_RATE as f32 / self.sample_rate as f32;
            dsp::resample::speed(&audio, ratio)
        };
        // A full queue means the card has stopped listening; drop the request.
        let _ = self.send.push(Message::Play(Arc::new(audio), looping));
    }

    fn stop(&mut self) {
        self.tidy();
        let _ = self.send.push(Message::Stop);
    }

    fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }
}

impl Mixer {
    fn retire(&mut self, audio: Audio) {
        if let Err(rtrb::PushError::Full(audio)) = self.finished.push(audio) {
            // Leaking is better than freeing on this thread.
            std::mem::forget(audio);
        }
    }

    fn take_messages(&mut self) {
        while let Ok(message) = self.receive.pop() {
            if let Some((old, _)) = self.leaving.take() {
                self.retire(old.audio);
            }
            self.leaving = self.current.take().map(|v| (v, FADE));
            if let Message::Play(audio, looping) = message {
                self.current = Some(Voice {
                    audio,
                    at: 0,
                    looping,
                });
            }
        }
    }

    /// Fill an interleaved buffer with `channels` samples per frame.
    pub fn fill(&mut self, out: &mut [f32], channels: usize) {
        self.take_messages();
        for frame in out.chunks_mut(channels.max(1)) {
            let mut sample = [0.0f32; 2];
            if let Some(v) = &mut self.current {
                if v.looping && v.at >= v.audio.len() {
                    v.at = 0;
                }
                if let Some(s) = v.audio.get(v.at) {
                    sample = *s;
                    v.at += 1;
                } else if let Some(v) = self.current.take() {
                    self.retire(v.audio);
                }
            }
            if let Some((v, left)) = &mut self.leaving {
                if let Some(s) = v.audio.get(v.at) {
                    let gain = *left as f32 / FADE as f32;
                    sample = [sample[0] + s[0] * gain, sample[1] + s[1] * gain];
                    v.at += 1;
                    *left -= 1;
                } else {
                    *left = 0;
                }
                if *left == 0 {
                    if let Some((v, _)) = self.leaving.take() {
                        self.retire(v.audio);
                    }
                }
            }
            if frame.len() == 1 {
                frame[0] = 0.5 * (sample[0] + sample[1]);
            } else {
                for (i, f) in frame.iter_mut().enumerate() {
                    *f = sample.get(i).copied().unwrap_or(0.0).clamp(-1.0, 1.0);
                }
            }
        }
        self.playing
            .store(self.current.is_some(), Ordering::Relaxed);
    }
}
