# TranceMakr: build plan

Follows [DESIGN.md](DESIGN.md). Status: draft for review; no code written yet.

## Approach

The riskiest question is whether it can sound professional, so that is answered first, with audio files and no interface. Each milestone ends with something you can hear or use, and a decision about whether to continue.

| # | Milestone | What you get | Your part |
|---|---|---|---|
| 1 | Sound proof | A 45-second drop as an audio file | Listen. **Go / no-go** |
| 2 | Whole song | Complete tracks from one command | Judge melody and structure |
| 3 | Talk to it | A basic app you operate through Claude | Make a track by talking |
| 4 | Real interface | The screen in the mockup | Use it, report what confuses you |
| 5 | Finished quality | Mastering, mix checks, export | Blind comparison with real tracks |
| 6 | Breadth | More sounds and subgenres | Choose the order |
| 7 | Release | Signed installers and setup guide | Install it fresh |

## Code layout

```
crates/
  dsp/        oscillators, filters, envelopes, effects; no dependencies on the rest
  engine/     voices, routing, scheduling, live and offline rendering
  song/       document, commands, history, file format
  composer/   harmony, melody, bass, drums, arrangement
  recipes/    sound recipes and the word dictionary, as data files
  analysis/   loudness, spectrum, clashes, width, plain-English findings
  mcp/        tool definitions
  cli/        render and analyse without the app
apps/
  desktop/    Tauri app and TypeScript interface
  bridge/     small program that connects Claude to the running app
tests/        reference renders and scripted conversations
```

## Milestone 1: sound proof

1. Workspace, formatting, linting, and CI on Windows, macOS and Linux.
2. DSP foundation: parameter smoothing, denormal protection, oversampling, and measurement helpers for the tests.
3. Band-limited oscillators, noise, sub, supersaw with free-running phases.
4. Envelopes, LFOs, state-variable filter, driven ladder filter, modulation routing.
5. Voice handling: polyphony, voice stealing without clicks, glide.
6. Synthesised kick, clap, closed and open hats, ride, crash.
7. Trance gate and kick-triggered pump.
8. Delay, reverb, chorus, saturation, EQ, compressor, basic limiter.
9. Minimal song format and `cli render`.
10. A hand-written 16-bar climax at 138 BPM plus an 8-bar build (about 42 seconds, with a tail): kick, bass, chords, lead, arpeggio, pad, riser.

**Done when**

- Unwanted aliasing in a sustained lead is at least 60 dB below the note up to C6, and tuning is within 1 cent.
- Rendering the same file twice on one platform gives identical audio.
- The file has no clicks, clipping or invalid samples.
- You receive the full mix, each part alone, and the lead with and without the gate and pump.

**Decision:** would you believe this came from a real track? If not, up to two focused rounds on sound. If it still fails, switch the synth layer to hosted plugins before building further.

## Milestone 2: whole song

1. Full song document: sections, parts, patterns, automation, seeds, versioning.
2. Command and history system, with undo and grouping.
3. Harmony: keys, progressions by mood, smooth voicing.
4. Motif-based melody generator with rule-based scoring; bass, arpeggio and drum generators.
5. Arrangement from an energy curve; automatic transitions.
6. About 25 recipes covering every role in an uplifting track.
7. Caching of rendered parts.

**Done when** 50 songs from different seeds all render, pass the technical checks and match the requested structure. You get five to rate.

**Decision:** do at least two of the five have a theme you'd want developed? If not, stay here.

## Milestone 3: talk to it

1. Live playback with safe background updates, and a no-allocation test on the audio thread.
2. Minimal Tauri window: play, stop, section list, Before/After, undo.
3. Analysis: loudness, tonal balance, clashes, width, punch, spectrogram image.
4. Word dictionary, first 40 words, with direction tests.
5. MCP tools from section 8 of the design, except mastering; revision checks and helpful errors.
6. Bridge program: localhost only, token, clear message when the app isn't open.
7. `.mcpb` bundle for Claude Desktop; setup for Claude Code.
8. Scripted conversations as tests, including vague, contradictory and impossible requests.

**Done when** you make a complete track without touching a technical control, any request can be undone in one step, and an edit you make mid-conversation isn't overwritten.

## Milestone 4: real interface

1. Energy ribbon, part rows, playhead, looping.
2. Sound panel with six sliders and "Show the real controls".
3. Clickable gate pattern; simple note editor.
4. Last-change card, variation picker, history list.
5. Autosave, crash recovery, project browser.
6. Keyboard use, screen-reader labels, readable contrast, reduced motion.
7. First run: a ready-made song playing within a minute, then a guided connection to Claude.

**Done when** someone who has never seen it can play, change and undo without help.

## Milestone 5: finished quality

1. Full channel strips, groups, sends and master chain.
2. True-peak limiter and loudness targets, checked against an independent tool.
3. Mix check with plain findings and suggested fixes.
4. Optional reference-track comparison: measured on your machine, never copied into the song.
5. Export to WAV, FLAC and separate parts.

**Done when** exports land within 0.5 LU of the target and below the peak ceiling, and in a loudness-matched blind comparison you don't reliably pick TranceMakr as the amateur track.

## Milestone 6: breadth

In whatever order you prefer: progressive, psy, tech and classic/acid styles; wavetable, hard sync, vowel and string sounds; stutter, tape-stop, vocoder and shimmer; a larger dictionary; defaults that learn from your picks; MIDI export.

Each new sound ships with recipes, dictionary support, tests and a demo.

## Milestone 7: release

1. Windows and macOS installers, signed so the system doesn't warn about them. Both platforms' signing costs money, and the accounts must be yours.
2. Updates, version migration, licence notices.
3. Plain-language guide with example prompts.
4. Trial on clean machines.

## Working rules

- Tests are written alongside each part, and reference renders change only when you approve the new sound.
- Performance budget: a full song plays using under half of one core on a mid-range laptop, and exports at least four times faster than real time.
- Every milestone produces audio for you to review, because listening is the one check that can't be automated.

## Needed from you

- **Before milestone 1:** three to five favourite tracks (names are enough), and good headphones or speakers for reviews.
- **By milestone 3:** Claude Desktop on your computer, and whether that is Windows or macOS.
- **Before release:** a choice of licence. The GitHub repository is currently public, and without a licence others can see the code but have no right to reuse it.
