//! Finishing: the mix check, and writing files.

use super::{Export, Outcome, Session};
use analysis::{balance, Balance, BANDS};
use engine::{Options, Target, SAMPLE_RATE};
use schemars::JsonSchema;
use serde::Deserialize;
use std::fs;
use std::path::Path;

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    Club,
    Streaming,
}

impl Style {
    pub fn target(self) -> Target {
        match self {
            Style::Club => Target::CLUB,
            Style::Streaming => Target::STREAMING,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Style::Club => "club",
            Style::Streaming => "streaming",
        }
    }
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Wav,
    Flac,
    Mp3,
    /// The notes only, for other music software.
    Midi,
}

#[derive(Deserialize, JsonSchema)]
pub struct CheckMix {
    /// A finished track to compare with: the name of a WAV, FLAC or MP3 file
    /// in the "references" folder inside the projects folder.
    pub reference: Option<String>,
}

type Writer = fn(&Path, &[[f32; 2]]) -> Result<(), String>;

fn samples(audio: &[[f32; 2]]) -> impl Iterator<Item = i32> + '_ {
    audio
        .iter()
        .flatten()
        .map(|s| (s.clamp(-1.0, 1.0) * 8_388_607.0) as i32)
}

fn wav(path: &Path, audio: &[[f32; 2]]) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let write = || -> Result<(), hound::Error> {
        let mut w = hound::WavWriter::create(path, spec)?;
        for s in samples(audio) {
            w.write_sample(s)?;
        }
        w.finalize()
    };
    write().map_err(|e| e.to_string())
}

fn flac(path: &Path, audio: &[[f32; 2]]) -> Result<(), String> {
    let data: Vec<[i32; 2]> = audio
        .iter()
        .map(|s| s.map(|v| (v.clamp(-1.0, 1.0) * 8_388_607.0) as i32))
        .collect();
    fs::write(path, crate::flac::encode(&data)).map_err(|e| e.to_string())
}

fn mp3(path: &Path, audio: &[[f32; 2]]) -> Result<(), String> {
    use mp3lame_encoder::{Bitrate, Builder, FlushNoGap, InterleavedPcm, Quality};
    let fail = |e: &dyn std::fmt::Debug| format!("MP3 encoder: {e:?}");
    let mut builder = Builder::new().ok_or("the MP3 encoder could not start")?;
    builder.set_num_channels(2).map_err(|e| fail(&e))?;
    builder.set_sample_rate(SAMPLE_RATE).map_err(|e| fail(&e))?;
    builder.set_brate(Bitrate::Kbps320).map_err(|e| fail(&e))?;
    builder.set_quality(Quality::Best).map_err(|e| fail(&e))?;
    let mut encoder = builder.build().map_err(|e| fail(&e))?;
    let mut out = Vec::new();
    // Lossy coding overshoots a little, so leave it room.
    let trim = dsp::db_to_gain(-0.3);
    for block in audio.chunks(8192) {
        let quieter: Vec<f32> = block.iter().flatten().map(|v| v * trim).collect();
        let flat = quieter.as_slice();
        out.reserve(mp3lame_encoder::max_required_buffer_size(block.len()));
        encoder
            .encode_to_vec(InterleavedPcm(flat), &mut out)
            .map_err(|e| fail(&e))?;
    }
    out.reserve(8192);
    encoder
        .flush_to_vec::<FlushNoGap>(&mut out)
        .map_err(|e| fail(&e))?;
    fs::write(path, out).map_err(|e| e.to_string())
}

/// Decode a WAV, FLAC or MP3 file to 48 kHz stereo (the first ten minutes).
pub(super) fn read_audio(path: &Path) -> Result<Vec<[f32; 2]>, String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::probe::Hint;
    let bad = |e: &dyn std::fmt::Display| format!("could not read {}: {e}", path.display());
    let file = fs::File::open(path).map_err(|e| bad(&e))?;
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut format = symphonia::default::get_probe()
        .format(
            &Hint::new(),
            stream,
            &Default::default(),
            &Default::default(),
        )
        .map_err(|e| bad(&e))?
        .format;
    let track = format.default_track().ok_or("that file holds no audio")?;
    let id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &Default::default())
        .map_err(|e| bad(&e))?;
    let (mut audio, mut rate) = (Vec::new(), SAMPLE_RATE);
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != id {
            continue;
        }
        let Ok(decoded) = decoder.decode(&packet) else {
            continue;
        };
        let spec = *decoded.spec();
        rate = spec.rate;
        let channels = spec.channels.count().max(1);
        let mut buffer = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buffer.copy_interleaved_ref(decoded);
        for frame in buffer.samples().chunks_exact(channels) {
            audio.push([frame[0], frame[(channels - 1).min(1)]]);
        }
        if audio.len() > rate as usize * 600 {
            break;
        }
    }
    if audio.is_empty() {
        return Err("that file holds no audio".into());
    }
    if rate != SAMPLE_RATE {
        audio = dsp::resample::speed(&audio, rate as f32 / SAMPLE_RATE as f32);
    }
    Ok(audio)
}

/// What is different from the reference, in plain words.
fn against(mine: &Balance, theirs: &Balance) -> Vec<String> {
    let mut notes = Vec::new();
    for (i, (name, _, _)) in BANDS.iter().enumerate() {
        let difference = mine.bands_db[i] - theirs.bands_db[i];
        if difference.abs() > 3.0 {
            notes.push(format!(
                "The {name} is {:.0} dB {} than in the reference.",
                difference.abs(),
                if difference > 0.0 {
                    "stronger"
                } else {
                    "weaker"
                }
            ));
        }
    }
    if mine.crest_db - theirs.crest_db > 3.0 {
        notes.push("It is spikier than the reference: more punch or glue would even it.".into());
    } else if theirs.crest_db - mine.crest_db > 3.0 {
        notes.push("It is flatter and more squashed than the reference.".into());
    }
    if notes.is_empty() {
        notes.push("The overall tone is close to the reference.".into());
    }
    notes
}

/// Rules of thumb for a trance mix. Wide on purpose.
fn rules(mine: &Balance) -> Vec<String> {
    let [sub, bass, low_mid, middle, presence, air] = mine.bands_db;
    let low = 10.0 * (10f32.powf(sub / 10.0) + 10f32.powf(bass / 10.0)).log10();
    let mut notes = Vec::new();
    let mut note = |when: bool, text: &str| {
        if when {
            notes.push(text.to_string());
        }
    };
    note(
        low < -6.0,
        "The low end is thin: raise the kick or bass, or the bass fader.",
    );
    note(
        low > -0.4,
        "Kick and bass swamp everything else: lower them, or raise the music fader.",
    );
    note(
        low_mid > -5.0,
        "It is muddy around the low middle: take a few dB off the low or middle of pads and bass.",
    );
    note(
        middle < -22.0,
        "The middle is hollow: melodies and leads may be too quiet.",
    );
    note(
        presence > -8.0,
        "It is harsh: ease the highs of the brightest sounds.",
    );
    note(
        air < -30.0,
        "It sounds dull: a little more high on hats or the whole mix.",
    );
    note(
        mine.mono_loss_db > 3.0,
        "A lot of it disappears in mono, as on some club systems: narrow the widest sounds.",
    );
    notes
}

impl Session {
    pub fn check_mix(&mut self, a: CheckMix) -> Outcome {
        let project = &self.project;
        if project.tracks.iter().all(|t| t.strip.mute) {
            return Err("there is nothing in the track to check".into());
        }
        let options = Options {
            keep_tracks: true,
            // Judge it as it would be released, like the reference.
            finish: Some(Target::CLUB),
            ..Default::default()
        };
        let mix = engine::render(project, &options)?;
        let mine = balance(&mix.audio, SAMPLE_RATE);
        let mut notes = Vec::new();

        match &a.reference {
            Some(name) => {
                // Only a plain file name, never a path elsewhere.
                if Path::new(name).file_name().and_then(|n| n.to_str()) != Some(name) {
                    return Err("give just the file's name, from the references folder".into());
                }
                let path = self.dir.join("references").join(name);
                let reference = balance(&read_audio(&path)?, SAMPLE_RATE);
                notes.extend(against(&mine, &reference));
            }
            None => notes.extend(rules(&mine)),
        }

        // Do the sections rise and fall the way their energy says?
        let loudness: Vec<(&str, u8, f32)> = project
            .sections
            .iter()
            .filter_map(|s| {
                let (first, length) = project.span(&s.name)?;
                let bar = 240.0 / project.bpm * SAMPLE_RATE as f32;
                let from = ((first - 1) as f32 * bar) as usize;
                let to = (((first - 1 + length) as f32 * bar) as usize).min(mix.audio.len());
                let part = mix.audio.get(from..to)?;
                Some((s.name.as_str(), s.energy, dsp::meter::lufs(part)))
            })
            .collect();
        if let Some(top) = loudness.iter().max_by_key(|s| s.1) {
            for other in &loudness {
                if other.1 + 2 < top.1 && other.2 > top.2 - 0.5 {
                    notes.push(format!(
                        "{} is as loud as {}, so {} will not feel like a lift.",
                        other.0, top.0, top.0
                    ));
                }
            }
        }
        // Anything you cannot hear?
        let whole = dsp::peak(&mix.tracks.iter().fold(Vec::new(), |mut sum, (_, t)| {
            sum.resize(sum.len().max(t.len()), [0.0; 2]);
            for (s, v) in sum.iter_mut().zip(t) {
                *s = [s[0] + v[0], s[1] + v[1]];
            }
            sum
        }));
        for (name, audio) in &mix.tracks {
            if dsp::peak(audio) < whole * 0.02 {
                notes.push(format!("{name} is so quiet it can hardly be heard."));
            }
        }
        if notes.is_empty() {
            notes.push("Nothing stands out. Trust your ears from here.".into());
        }

        let folder = self.dir.join("references");
        let _ = fs::create_dir_all(&folder);
        Ok(serde_json::json!({
            "notes": notes,
            "measured": mine,
            "sections_lufs": loudness.iter().map(|s| serde_json::json!([s.0, s.2])).collect::<Vec<_>>(),
            "references_folder": folder,
        })
        .to_string()
        .into())
    }

    /// Reference tracks on hand.
    pub(super) fn references(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.dir.join("references"))
            .into_iter()
            .flatten()
            .filter_map(|f| f.ok()?.file_name().into_string().ok())
            .filter(|n| {
                let n = n.to_lowercase();
                [".wav", ".flac", ".mp3"].iter().any(|e| n.ends_with(e))
            })
            .collect();
        names.sort();
        names
    }

    pub fn export(&self, a: Export) -> Outcome {
        let folder = self.dir.join("exports");
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let style = a.style.unwrap_or(Style::Club);
        let (name, mix, formats) = match &a.sound {
            Some(s) => {
                self.find(s)?;
                let audio = engine::audition(&self.project, s, None)?;
                let mix = engine::Mix {
                    audio,
                    tracks: Vec::new(),
                };
                (s.clone(), mix, vec![Format::Wav])
            }
            None => {
                if self.project.tracks.is_empty() {
                    return Err("the track is empty; name a sound to export".into());
                }
                let options = Options {
                    keep_tracks: a.parts,
                    finish: Some(style.target()),
                    ..Default::default()
                };
                (
                    format!("track ({})", style.name()),
                    engine::render(&self.project, &options)?,
                    vec![Format::Wav, Format::Mp3],
                )
            }
        };
        let formats = a.formats.filter(|f| !f.is_empty()).unwrap_or(formats);
        let stem = format!("{} - {name}", self.project.name);
        let mut saved = Vec::new();
        let failed = |e: String| format!("could not write the file: {e}");
        for format in formats {
            if format == Format::Midi {
                if a.sound.is_none() {
                    let path = folder.join(format!("{} - notes.mid", self.project.name));
                    fs::write(&path, super::midi::encode(&self.project))
                        .map_err(|e| failed(e.to_string()))?;
                    saved.push(path.display().to_string());
                }
                continue;
            }
            let (ext, write): (_, Writer) = match format {
                Format::Wav => ("wav", wav),
                Format::Flac => ("flac", flac),
                Format::Mp3 => ("mp3", mp3),
                Format::Midi => continue,
            };
            let path = folder.join(format!("{stem}.{ext}"));
            write(&path, &mix.audio).map_err(failed)?;
            saved.push(path.display().to_string());
        }
        if !mix.tracks.is_empty() {
            let parts = folder.join(format!("{} - parts", self.project.name));
            fs::create_dir_all(&parts).map_err(|e| e.to_string())?;
            // One shared trim, so the parts still add up in the same balance.
            let loudest = mix
                .tracks
                .iter()
                .map(|t| dsp::peak(&t.1))
                .fold(1.0f32, f32::max);
            for (sound, audio) in &mix.tracks {
                let trimmed: Vec<[f32; 2]> = audio
                    .iter()
                    .map(|s| [s[0] / loudest, s[1] / loudest])
                    .collect();
                wav(&parts.join(format!("{sound}.wav")), &trimmed).map_err(failed)?;
            }
            saved.push(parts.display().to_string());
        }
        let mut text = format!("Saved {}", saved.join(" and "));
        if a.sound.is_none() {
            text += &format!(
                ". It measures {:.1} LUFS with peaks at {:.1} dBTP.",
                dsp::meter::lufs(&mix.audio),
                dsp::meter::true_peak_db(&mix.audio)
            );
        }
        Ok(text.into())
    }
}
