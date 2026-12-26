//! The sound card's thread must never allocate or free memory.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use studio::player::{channel, Output};

thread_local! {
    static WATCHING: Cell<bool> = const { Cell::new(false) };
    static TOUCHED: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

fn note() {
    if WATCHING.with(Cell::get) {
        TOUCHED.with(|t| t.set(t.get() + 1));
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        note();
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        note();
        System.dealloc(p, l);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn playing_switching_and_stopping_touch_no_memory() {
    let (mut control, mut mixer) = channel(48_000);
    let mut out = vec![0.0f32; 1024];
    let run = |mixer: &mut studio::player::Mixer, out: &mut Vec<f32>| {
        WATCHING.with(|w| w.set(true));
        for _ in 0..8 {
            mixer.fill(out, 2);
        }
        WATCHING.with(|w| w.set(false));
    };
    control.play(vec![[0.5, 0.5]; 3000], true);
    run(&mut mixer, &mut out);
    assert!(control.is_playing() && out[0] == 0.5);
    control.play(vec![[0.2, 0.2]; 100], false);
    run(&mut mixer, &mut out);
    assert!(!control.is_playing());
    control.play(vec![[0.2, 0.2]; 9000], false);
    control.stop();
    run(&mut mixer, &mut out);
    assert_eq!(TOUCHED.with(Cell::get), 0);
}
