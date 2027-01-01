# TranceMakr

Make trance from sounds you build yourself, by saying what you want. Windows.
See [the design](docs/DESIGN.md) and [the plan](docs/PLAN.md).

## Install

1. Run `TranceMakr-Setup.exe`. Windows may warn that the publisher is unknown: choose
   **More info**, then **Run anyway**.
2. Open **TranceMakr** from the Start menu.
3. Once only: quit Claude completely (right-click its icon by the clock, **Quit**), press
   **Connect to Claude**, then open Claude.

After that, open TranceMakr yourself, or ask Claude for a sound and it opens it for you.
To update, close TranceMakr and run the newer setup, then reopen Claude. There is no need to connect again.

## By hand

Pick a sound on the left. The six blocks are the chain it passes through: click one to
see its controls, or turn it off to hear what it was doing. Drag the dots to reshape how
a note starts and fades, and click the chop squares to change its rhythm. Every change
can be undone.

## Building a track

The **Track** screen shows the song as sections (intro, build, drop and so on) with a
row for each sound. Click a section to rename, resize, move or delete it, add a
riser or other lead-in, or make it open up or fade. Click a square where a sound meets a
section to draw what it plays there, or use a quick rhythm. Or ask Claude: "lay out a
six minute track and start with a kick and bass in the intro."

## Finishing

On the **Mix** screen, balance the sounds, press **Check the mix** for plain-language
advice, then **Save**. "Club" is loud (-8 LUFS); "Streaming" is a little quieter
(-10 LUFS) for services that turn music down anyway. You get WAV and MP3, plus FLAC or
each sound separately if you tick them. To compare with a favourite track, put its file
in `Documents\TranceMakr\references`.

## Working from a track you like

Put its WAV, FLAC or MP3 in `Documents\TranceMakr\references`, then open **Recreate**.

1. **Read it** finds the tempo, key, sections, kick and bass. **Build this layout** makes a
   song of the same shape, with a starting kick and bass.
2. To copy a sound, find a moment where it plays on its own, give the start and length in
   seconds, and press **Find this sound**. It takes up to a minute and offers three versions.

You get a close relative of the track, not a copy. It cannot pull sounds out of a busy
section, and melodies are not transcribed. Keep recreations for yourself.

## Things to try

- "Make a new project. Start from a pure tone and make me a deep thump."
- "Take that and make it metallic, like a cymbal."
- "I want something long that creeps in slowly, then chop it into a gallop."
- "Give me three versions of that and I'll pick."
- "Make it sound like it's talking." Or a choir, a harp, strings, something screaming,
  glitchy, shimmering, or winding down like a record switched off.
- "Go back to how it was."

Songs and exported sounds are saved in `Documents\TranceMakr`.

## Ideas and styles

On the **Track** screen you can lay out a whole song in a style (uplifting, progressive,
psy or tech) and ask for bass, chord, arpeggio or melody ideas in a key. In the Sound Lab,
**Vocoder** under Colour makes one sound take on the movement of another. Claude can
remember what you like ("remember I like dry basses"). The **Help** button explains the
rest.

## Where it is

Milestones 2 to 5: make sounds, arrange them into a track, mix it and save the finished
file, by talking to Claude or by hand. The "One wave" demo is a short two-section track.

## For developers

`cargo test` runs everything except the window. `cargo run --release -p trancemakr-cli --
render projects/one-wave.json renders` renders the demo to WAV files. The Windows
package is built by CI.

MP3 files are made with [LAME](https://lame.sourceforge.io/) (LGPL), built from source
by the `mp3lame-encoder` crate. The installer includes `THIRD-PARTY.txt`, listing every
library and its licence.
