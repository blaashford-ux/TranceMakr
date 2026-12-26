# TranceMakr

Make trance from sounds you build yourself, by saying what you want. Windows.
See [the design](docs/DESIGN.md) and [the plan](docs/PLAN.md).

## Install

1. Download `TranceMakr.mcpb`.
2. Double-click it. Claude Desktop asks to install it; say yes.
3. In Claude Desktop, say: **"Open TranceMakr and play me the kick."**

The window opens by itself. Claude asks permission the first time it uses each tool.
Close TranceMakr before installing a newer version.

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
