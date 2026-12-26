# TranceMakr: design

Status: draft for review. The build order is in [PLAN.md](PLAN.md).

## 1. What it is

A desktop app that makes finished trance tracks from sounds it generates itself. You say what you want in plain English to Claude. Claude operates the app, and you listen and react.

> "Start an uplifting track, a bit melancholy, about six and a half minutes."
> "The lead is too harsh. Warmer, and make it stutter in the breakdown."
> "The drop doesn't hit hard enough."

You never need to know that the second request means *lower the filter cutoff, reduce the detune, and add a sixteenth-note gate from bar 97*. You can ask, and the app will tell you.

### What "done" means

1. Someone with no music training can go from one sentence to a complete, exported track.
2. Every sound is synthesised. There are no samples, loops or recordings, and no AI-generated audio.
3. The result stands up beside commercial releases in tone, loudness and structure.
4. Nothing you try can break the song. Every change can be undone and compared with what came before.

### Not in the first version

Recording vocals or instruments, live DJ performance, other genres, collaboration, mobile, and loading third-party plugins.

## 2. The central ideas

**Three layers, and you live in the top one.**

| Layer | Example | Who uses it |
|---|---|---|
| Words | "warmer", "more urgent", "bigger drop" | You |
| Recipes | "uplifting lead", "rolling bass", "16-bar build" | Claude, and you by name |
| Controls | cutoff 2.1 kHz, detune 18 cents, release 240 ms | Claude, and you if you're curious |

**You are the ears; the app gives Claude instruments.** Claude cannot be relied on to hear audio. The app therefore measures every change (loudness, tonal balance, clashes between parts, stereo width, punch) and reports it to Claude as numbers and pictures. That catches technical faults. It cannot tell whether a melody is moving. For taste, the app offers two or three versions and you pick.

**The song is a document, not a recording.** A project stores notes, sound settings and arrangement. Audio is computed from it, so everything stays editable, and the same project always gives the same audio.

**Good by default.** Recipes start from settings that already work. Controls have musical limits, so "much brighter" gets bright without becoming painful. Going past a limit takes a deliberate request.

## 3. Using it

You have two windows: Claude, where you talk, and TranceMakr, where you see, play and compare.

![Main screen](mockup/main-screen.png)

An interactive version is in [mockup/main-screen.html](mockup/main-screen.html).

- **Energy ribbon.** The song drawn as one rising and falling shape, because tension and release is what trance is about. Click a section to hear it.
- **Parts.** One row per instrument, named for its job: Kick, Bass, Chords, Lead.
- **Sound panel.** Six plain sliders per sound: Brightness, Warmth, Width, Grit, Space, Movement. "Show the real controls" opens everything underneath.
- **Stutter pattern.** The trance gate as sixteen boxes you can click.
- **Last change.** Your words, what was done, and a Before/After switch at matched loudness, so louder doesn't pass for better.
- **Mix check.** Plain statements such as "Bass and kick are clear of each other", not meters.

Everything Claude can do is also possible by hand, and both edit the same song. If you move a slider, Claude sees it.

**A typical session:** describe the track → hear a 30-second sketch of the main theme → choose from three melodies → get a full arrangement → fix things by describing them → export.

## 4. The sound toolbox

This is the full breadth of the engine. *Core* is needed for a complete track. *Later* adds variety.

### 4.1 Making a raw sound

| Tool | Plain meaning | Trance use | When |
|---|---|---|---|
| Basic waves (sine, triangle, saw, square/pulse) | The raw tones | Everything | Core |
| Supersaw | Many slightly out-of-tune saws at once | The signature huge lead and chords | Core |
| Sub oscillator | A deep tone underneath | Bass weight | Core |
| Noise (white, pink, filtered) | Hiss | Hats, claps, risers, air | Core |
| Pulse width modulation | A square wave that breathes | Warm pads | Core |
| FM / phase modulation | One wave wobbling another very fast | Bells, metallic plucks, acid-psy bass | Core |
| Hard sync | One wave forced to restart by another | Tearing, screaming leads | Later |
| Ring modulation | Two waves multiplied | Metallic effects | Later |
| Wavetable | A tone that morphs through many shapes | Evolving pads, modern leads | Later |
| Formant ("vowel") synthesis | Tones shaped like a mouth | Synthetic choir "aah" | Later |
| Plucked-string model | A simulated string | Plucks, guitar-like tones | Later |
| Granular, from the app's own sounds | A sound broken into tiny grains | Atmospheres | Later |

### 4.2 Shaping it

| Tool | Plain meaning | When |
|---|---|---|
| Envelopes (attack, decay, sustain, release) | How a note starts, holds and fades | Core |
| Filters (low, high, band, notch) with resonance | Removing part of the tone; the classic opening sweep | Core |
| Ladder filter with drive | A warmer, vintage-style filter; also the acid "squelch" | Core |
| Comb and vowel filters | Hollow or voice-like colouring | Later |
| LFOs | Slow, automatic movement, locked to the beat | Core |
| Modulation routing | Any mover can control any setting | Core |
| Glide | Notes sliding into each other | Core |
| Unison and stereo spread | Copies, detuned and spread wide | Core |
| Note velocity and gentle randomness | Stops repetition sounding mechanical | Core |

### 4.3 Rhythm on a sound

| Tool | Plain meaning | When |
|---|---|---|
| **Trance gate** | Chops a held sound into a rhythm. Pattern of 16 or 32 steps, each with its own level and length, softened edges, swing, and a blend with the ungated sound | Core |
| **Sidechain pump** | Everything ducks when the kick hits, giving the breathing pulse. Drawn as an exact shape triggered by the kick, so it is consistent | Core |
| Arpeggiator | Turns a chord into a running pattern | Core |
| Synced delay | Echoes that land on the beat | Core |
| Stutter, tape-stop, reverse | Fills and transitions | Later |

### 4.4 Effects and space

- **Core:** reverb (calculated, never a recording of a room), stereo and ping-pong delay, chorus, phaser, flanger, saturation and distortion, EQ, compressor, stereo width, transient shaping (punch).
- **Later:** multiband distortion, bit-crusher, frequency shifter, shimmer reverb, vocoder, dynamic EQ.

### 4.5 Drums and transitions, all synthesised

- **Kick:** a sine falling quickly in pitch, plus a click and drive. Tuned to the song's key.
- **Clap and snare:** layered noise bursts, with tone for body. Includes the accelerating snare roll.
- **Hats, ride, crash:** clusters of inharmonic square waves and filtered noise.
- **Toms, percussion:** pitched sines, noise and FM.
- **Transitions:** risers, falls, impacts, reverse swells, sub drops, wind.

### 4.6 Mixing and mastering

Each part has EQ, dynamics, pan, sends and level. Parts feed groups (drums, bass, music, effects), then a master chain: gentle bus compression, tonal EQ, bass kept mono, soft clipping, and a true-peak limiter.

Starting export targets, to be tuned by listening:

| Export | Loudness | True-peak ceiling |
|---|---|---|
| Club | about −8 LUFS | −1 dBTP |
| Streaming | about −10 LUFS | −2 dBTP |

Spotify advises keeping peaks below −2 dBTP for masters louder than −14 LUFS, hence the lower streaming ceiling. Files export as 24-bit WAV and FLAC, plus a separate file per part.

## 5. The music toolbox

Good sounds with weak writing still make a weak track, so composition gets its own engine.

- **Harmony:** keys and scales, proven progressions by mood, voicings that move smoothly, a lift in key for the climax.
- **Melody:** built from a short motif that is repeated, varied and answered. Strong beats favour chord notes, there is one clear peak per phrase, and the range stays singable. Several candidates are produced and the weakest are discarded by rule.
- **Bass:** offbeat, rolling sixteenths, or a triplet gallop. Always leaves room for the kick.
- **Drums:** patterns with fills at the ends of phrases.
- **Arrangement:** sections in multiples of 8 bars, each with an energy level that decides which parts play and how open the filters are.
- **Transitions:** placed automatically at section joins and adjustable.

Claude can write exact notes itself or ask the engine for candidates. The engine checks both against the key and range and points out clashes.

**Subgenres:** uplifting (138 BPM), progressive (about 130), psy (about 142), tech (about 138), classic late-90s/acid (about 136). Uplifting is built first.

**Example shape, uplifting at 138 BPM:** 224 bars, about 6:30.

| Section | Bars | Energy | What happens |
|---|---|---|---|
| Intro | 32 | 3 | Drums build up; easy for a DJ to mix |
| Groove | 32 | 5 | Bass arrives; hints of the theme |
| Short break | 16 | 3 | Drums drop out |
| Groove 2 | 16 | 6 | Fuller return |
| Main breakdown | 48 | 2 | Pads, then the full melody, no drums |
| Build | 16 | 8 | Riser, snare roll, filters opening |
| Climax | 32 | 10 | Everything |
| Outro | 32 | 3 | Elements leave one by one |

## 6. How words become sound

A dictionary maps each word to a direction across several controls. For a supersaw lead, for example:

- **warmer:** filter down, slight drive up, gentle cut around 3–5 kHz, low-mids up a little
- **wider:** more stereo spread and detune, with the low end kept mono
- **more aggressive:** shorter attack, more drive, more resonance, more upper mids
- **dreamier:** slower attack, longer release, more reverb and delay, softer top

Each entry has an amount (a touch, some, a lot), depends on the type of sound, and names a measurement that should move. After "warmer" the measured brightness must actually fall. If it doesn't, the app tells Claude so, and Claude corrects it or admits it.

Claude handles the open-ended part: metaphors, references to other tracks, conflicting requests. The dictionary keeps results consistent from one conversation to the next. Picks you make can later bias the defaults towards your taste.

## 7. Architecture

```
 Claude Desktop / Claude Code
        │  MCP (stdio)
        ▼
 trancemakr-bridge ──── localhost, with token ───┐
                                                 ▼
┌──────────────────── TranceMakr desktop app ─────────────────────┐
│  Screen (TypeScript) ──► Commands ◄── MCP tools                 │
│                             │                                   │
│                       Song document ──► history, autosave       │
│             ┌───────────────┼──────────────────┐                │
│          Composer      Word dictionary      Analysis            │
│                             │                  ▲                │
│                       Audio engine ────────────┘                │
│                    live playback │ offline render               │
└─────────────────────────────────────────────────────────────────┘
```

### Technology choices

| Area | Choice | Why | Considered instead |
|---|---|---|---|
| Engine | Rust | Predictable real-time performance, memory safety, runs and tests without a sound card | C++/JUCE: more mature audio ecosystem, but commercial or AGPL licensing and slower to change safely. Web Audio: too little control over quality |
| Sound code | Our own, with libraries for FFT and loudness (`rustfft`, `ebur128`) | The sound *is* the product | FunDSP: useful for prototypes. Wrapping Surge XT: excellent but GPL, and harder to give plain-language control. It is the fallback (section 9) |
| App shell | Tauri 2 | Small installer; the engine lives in the same process | Electron: heavier, with the engine in a separate process |
| Sound output | `cpal` | Windows, macOS and Linux | |
| MCP | `rmcp`, the official Rust SDK | Actively maintained | |
| Connecting Claude | `.mcpb` bundle | Double-click to install in Claude Desktop, no config files | Editing JSON by hand: poor for this user |

### Rules the engine follows

- Live playback and export use the same code. What you hear is what you get.
- The audio thread never waits: no memory allocation, locks or file access. Tests enforce it.
- Oscillators are band-limited, and distortion runs at a higher internal sample rate. Skipping this is the usual cause of "cheap digital" sound.
- Control changes are smoothed to avoid clicks. Bigger edits are prepared in the background and crossfaded in on a bar line.
- Every random choice has a stored seed.
- Settled parts are cached as audio, so a full song plays on an ordinary laptop.

### Song file

One human-readable JSON file per project, with a format version and migrations. It holds tempo, key, sections, parts, patterns, sounds, automation, mix and seeds. Every edit, by you or Claude, is a command with a reversible result, a plain-English description and your original words. That one design provides undo, Before/After, variations and the history list.

### Privacy and safety

The app itself is offline; what you type to Claude, and the song data Claude reads, goes through your Claude account. The bridge accepts connections only from your own computer, using a secret token. MCP tools can touch only the TranceMakr projects folder: no arbitrary paths, no commands, no permanent deletion.

## 8. The MCP interface

Few tools, each at the level of musical intent. Exposing every knob would mean hundreds of tools and worse decisions.

| Group | Tool | Purpose |
|---|---|---|
| Look | `get_song` | Overview: key, sections, parts, recent changes, revision |
| | `get_part` | Notes, sound and automation for one part |
| | `find_sounds` | Search recipes by description |
| | `explain` | Plain-English account of a sound, term or change |
| Create | `new_song` | From mood, subgenre, length |
| | `set_arrangement` | Add, move, resize sections; set energy |
| | `compose` | Generate candidates for melody, chords, bass or drums |
| | `edit_notes` | Exact note changes |
| | `design_sound` | Pick a recipe or build a sound from scratch |
| Change | `shape_sound` | Words and amounts: warmer, a little |
| | `set_controls` | Exact settings when words aren't enough |
| | `set_rhythm` | Gate, pump, arpeggio, swing |
| | `automate` | Change over time: "open up across the build" |
| | `mix` | Levels, space and placement |
| Judge | `analyze` | Measurements, spectrogram image and plain findings |
| | `make_variations` / `choose_variation` | Offer options, keep one |
| | `play` | Play a section or a comparison in the app |
| Keep | `history` | List, undo, redo, name a checkpoint |
| | `master_and_export` | Finish and write files |

**Shared behaviour**

- Edits state which revision they are based on. If you changed something meanwhile, Claude must look again instead of overwriting you.
- Edits return what changed, the before and after measurements, and any warnings.
- Several edits can be grouped, so one request is one undo.
- Errors say what to do next: "No part called 'melody'. Did you mean Lead?"
- Long jobs report progress and can be cancelled.
- The server also ships a short producer's guide, so Claude knows the working method: sketch first, one change at a time, check, then ask you.

## 9. How we'll know it's good

**Automatic, on every change**

- Tuning, aliasing, clicks, silence, clipping and invalid numbers checked for every sound.
- Reference renders compared with approved versions, so nothing changes sound by accident.
- Every dictionary word checked for moving its measurement the right way.
- Every subgenre rendered from many random seeds and checked for loudness, balance, kick/bass clashes and mono compatibility.
- Scripted conversations run through the MCP tools.

**By ear, which only you can do**

At each milestone you get audio to judge, some of it blind beside commercial tracks you choose. The numbers cannot sign off "professional". You do.

### Main risks

| Risk | Response |
|---|---|
| The sound is competent but not professional | Tested first, before any interface is built. Fallback: host Surge XT or other CLAP plugins behind the same recipes |
| Melodies are correct but forgettable | Several candidates each time, a motif-based method, and your picks. Review early |
| Claude misjudges a change it can't hear | Measurements, matched-loudness Before/After, one-step undo |
| Clicks or dropouts on slower machines | Cached parts, a performance budget tested continuously |
| Two windows feels awkward | Try it in real use. A chat panel inside the app is possible later but needs a separately billed API key |

## 10. Decisions for you

The plan uses the default unless you say otherwise.

1. **Which computer first?** Default: Windows and macOS are both built from the start, tested hands-on on whichever you use.
2. **Where do you talk?** Default: in Claude Desktop, using your existing Claude account.
3. **Which style first?** Default: uplifting at 138 BPM.
4. **Which tracks should it stand beside?** Three to five favourites would calibrate the sound better than any description. They are measured for comparison, never copied or sampled.

## Glossary

- **Arpeggio:** a chord played one note at a time.
- **Automation:** a setting that changes by itself during the song.
- **BPM:** beats per minute.
- **Breakdown / build / drop:** the calm section, the rising tension, and the release.
- **Cutoff:** the point where a filter starts removing sound.
- **Detune:** putting copies slightly out of tune for thickness.
- **LUFS:** the standard measure of how loud music feels.
- **MCP:** the standard that lets Claude operate other software.
- **Resonance:** emphasis at the cutoff, giving a whistle or squelch.
- **Sidechain:** one sound controlling another, here the kick ducking the rest.
- **True peak (dBTP):** the real highest level once played through a speaker.

## Sources

- [rmcp](https://docs.rs/crate/rmcp/3.12.1) (3.17.0 was current on crates.io when this was written)
- [MCP bundles for Claude Desktop](https://claude.com/docs/connectors/building/mcpb)
- [Streaming loudness and true peak](https://www.izotope.com/en/learn/mastering-for-streaming-platforms.html)

Trance conventions, sound recipes and loudness targets are working knowledge and starting points. The listening reviews are there to correct them.
