# TranceMakr

Build trance from sounds you make yourself, by saying what you want.
See [the design](docs/DESIGN.md) and [the plan](docs/PLAN.md).

## Where it is

Milestone 1: the sound engine. Every sound in the demo loop starts as one sine wave.
There is no app or Claude connection yet.

```bash
cargo run --release -p trancemakr-cli -- render projects/one-wave.json renders
```

| Output | What it is |
|---|---|
| `renders/loop.wav` | 16 bars: 8 of build, 8 of drop |
| `renders/sounds/` | Each sound on its own, played twice |
| `renders/steps/` | Each sound after each step, in order |
| `renders/tracks/` | Each sound's lane from the loop |

The sounds, their steps and the loop are all in
[projects/one-wave.json](projects/one-wave.json). A sound `from` another starts
with all its parent's steps.
