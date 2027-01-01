# TranceMakr: build plan

Follows [DESIGN.md](DESIGN.md). Status: milestone 1 approved; milestones 2 to 7 built as far as needed for personal use, awaiting trial. **Windows only.**

## Approach

The core experience is "describe a sound, hear it, push it around". It is built and tested first, with the Claude connection early. Each milestone ends with something you can hear or use.

| # | Milestone | What you get | Your part |
|---|---|---|---|
| 1 | One wave, many sounds | A short loop, every sound descended from one sine wave | Listen. **Go / no-go on quality** |
| 2 | Talk to the Sound Lab | Make and reshape sounds by talking to Claude | Make the sounds in your head. **Go / no-go on the idea** |
| 3 | Sound Lab screen | See the chain, waveform, family tree and steps | Report what confuses you |
| 4 | Build a track | Patterns, timeline, sections, automation | Finish a whole track |
| 5 | Finished quality | Mixer, mastering, mix checks, export | Blind comparison with real tracks |
| 6 | Breadth and help | More tools, styles, optional suggestions | Choose the order |
| 7 | Release | Signed installers and guide | Install it fresh |

## Code layout

```
crates/
  dsp/        oscillators, filters, envelopes, gate, effects
  engine/     sound chains, voices, capture, scheduling, live and offline rendering
  project/    sounds, family tree, patterns, timeline, commands, history, file format
  words/      moves and the word dictionary, as data files
  composer/   optional suggestions
  analysis/   measurements, waveform and spectrum images, plain findings
  mcp/        tool definitions
  cli/        render and analyse without the app
apps/
  desktop/    Tauri app and TypeScript interface
  bridge/     small program that connects Claude to the running app
tests/        reference renders and scripted conversations
```

## Milestone 1: one wave, many sounds

1. Workspace, linting and CI on Windows.
2. Band-limited sine and basic waves, envelopes (including pitch), filters, distortion, FM with feedback, ring modulation.
3. Trance gate, kick-triggered pump, delay, reverb, basic limiter.
4. Sound chains, parent and child sounds, capture, pitch, reverse and slice.
5. A minimal project file and `cli render`.
6. From a single sine: kick, bass, clap, hat, cymbal, plucked note, chopped lead, pad and riser, then a 16-bar loop at 138 BPM.

**Done when** renders are identical between runs, free of clicks and clipping, and unwanted aliasing is at least 60 dB below the note up to C6. You receive each sound, its steps in order, and the loop.

**Decision:** are these sounds good enough to build on? If not, up to two rounds of work on the sound before going further.

## Milestone 2: talk to the Sound Lab

1. Commands and history, with undo, so every change is reversible.
2. Live playback with safe updates; no memory allocation on the audio thread.
3. Analysis: pitch, attack, length, brightness, loudness, waveform and spectrum images.
4. Word dictionary, first 40 words and moves, each tested to shift its measurement the right way.
5. The sound tools from section 8 of the design, the bridge (local only, token) and the `.mcpb` bundle for Claude Desktop.
6. A bare window: play, undo, list of sounds.
7. Scripted conversations as tests, including vague and contradictory requests.

**Done when** you can get from a bare tone to a kick and a chopped lead by talking, without using a technical term.

**Decision:** does it feel like telling it what's in your head? If not, fix the conversation before building screens.

## Milestone 3: Sound Lab screen

1. Family tree, chain of blocks, controls for each block, switch a block off.
2. Waveform and spectrum, drawable envelope and gate pattern.
3. Steps list, Before/After at matched loudness, variation picker.
4. Autosave, crash recovery, projects.

**Done when** every control Claude can set can also be set by hand.

## Milestone 4: build a track

1. Patterns and a note editor; drum grid.
2. Timeline with sections, one lane per sound, loops, automation curves, energy ribbon.
3. Track tools for Claude: patterns, arrangement, automation.
4. Transitions: risers, falls, impacts, snare rolls.
5. Caching so a full track plays smoothly. *Not done: a six-minute track takes about 8 seconds to prepare on a 4-core machine, and one section about a second. Add caching if that gets in the way.*

**Done when** you have made a complete track of your own, start to finish.

## Milestone 5: finished quality

1. Mixer with channel strips, groups, sends and master chain.
2. True-peak limiter and loudness targets, checked against an independent tool.
3. Mix check in plain language; optional reference-track comparison.
4. Export to WAV, FLAC and separate parts.

*As built: each sound has tone, punch, room, echo and mute; groups are faders (drums, bass, music, effects) without their own processing; loudness and true peak were checked against ffmpeg. MP3 (320 kbps) was added. The mix check's rules without a reference are rough rules of thumb. The blind comparison is yours to do.*

**Done when** exports meet the targets and, in a loudness-matched blind comparison, you don't reliably pick yours as the amateur track.

## Milestone 6: breadth and help

Wavetable, hard sync, vowel and string sounds; stutter, tape-stop, vocoder and shimmer; more words; defaults that learn your taste; optional melody and structure suggestions; other trance styles; MIDI export.

*Built. The vocoder shapes one of your sounds with another (there is no recorded voice). "Learning your taste" is notes Claude keeps plus a count of the words you use; it does not change what a word does.*

## Milestone 7: release

A signed Windows installer (the signing account is yours and costs money), updates, licence notices, plain-language guide, trial on clean machines.

*TranceMakr is for its owner's own use, so this milestone is closed. Done: licence notices, in-app guide, and CI installs and drives the app on a clean machine. Not being done: code signing, automatic updates and a licence for TranceMakr. Revisit these if others are to install it.*

## Milestone 8: work from a track

Read a reference (tempo, key, sections, kick and bass) and match sounds that play on their own. Not done: splitting a mix into instruments, transcribing melodies and chords.

## Working rules

- Tests are written alongside each part; reference renders change only when you approve the new sound.
- A full track plays using under half of one core on a mid-range laptop.
- Every milestone produces audio for you to judge.

## Needed from you

- **Before milestone 1:** the two videos if you can find them, or a few favourite tracks.
- **For milestone 2:** Claude Desktop on your Windows PC.
- **Before release:** a licence choice. The repository is currently public.
