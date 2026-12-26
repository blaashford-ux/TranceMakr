# TranceMakr

Make trance from sounds you build yourself, by saying what you want. Windows.
See [the design](docs/DESIGN.md) and [the plan](docs/PLAN.md).

## Install

1. Run `TranceMakr-Setup.exe`. Windows may warn that the publisher is unknown: choose
   **More info**, then **Run anyway**.
2. Open **TranceMakr** from the Start menu.
3. Once only, press **Connect to Claude**, then **Install** in Claude Desktop.

After that, open TranceMakr yourself, or ask Claude for a sound and it opens it for you.
To update, close TranceMakr and run the newer setup, then press Connect to Claude again.

## Things to try

- "Make a new project. Start from a pure tone and make me a deep thump."
- "Take that and make it metallic, like a cymbal."
- "I want something long that creeps in slowly, then chop it into a gallop."
- "Give me three versions of that and I'll pick."
- "Go back to how it was."

Songs and exported sounds are saved in `Documents\TranceMakr`.

## Where it is

Milestone 2: make and reshape sounds by talking. Building new tracks comes in
milestone 4; the "One wave" demo has a loop you can play.

## For developers

`cargo test` runs everything except the window. `cargo run --release -p trancemakr-cli --
render projects/one-wave.json renders` renders the demo to WAV files. The Windows
package is built by CI.
