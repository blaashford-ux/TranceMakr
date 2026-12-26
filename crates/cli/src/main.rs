use project::Project;
use std::fs;
use std::path::Path;

const USAGE: &str = "usage: trancemakr render <project.json> [output folder]";

fn write(path: &Path, audio: &[[f32; 2]]) -> Result<(), Box<dyn std::error::Error>> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: engine::SAMPLE_RATE,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec)?;
    for s in audio.iter().flatten() {
        w.write_sample((s.clamp(-1.0, 1.0) * 8_388_607.0) as i32)?;
    }
    Ok(w.finalize()?)
}

fn slug(text: &str) -> String {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    words.join("-")
}

fn loudness(audio: &[[f32; 2]]) -> Result<f64, ebur128::Error> {
    let mut meter = ebur128::EbuR128::new(2, engine::SAMPLE_RATE, ebur128::Mode::I)?;
    meter.add_frames_f32(audio.as_flattened())?;
    meter.loudness_global()
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (file, out) = match args.as_slice() {
        [cmd, file] if cmd == "render" => (file, "renders"),
        [cmd, file, out] if cmd == "render" => (file, out.as_str()),
        _ => return Err(USAGE.into()),
    };
    let project = Project::from_json(&fs::read_to_string(file)?)?;
    let out = Path::new(out);

    for (i, sound) in project.sounds.iter().enumerate() {
        let name = format!("{:02}-{}", i + 1, slug(&sound.name));
        fs::create_dir_all(out.join("steps").join(&name))?;
        fs::create_dir_all(out.join("sounds"))?;
        write(
            &out.join("sounds").join(format!("{name}.wav")),
            &engine::audition(&project, &sound.name, None)?,
        )?;
        for (n, step) in sound.steps.iter().enumerate() {
            let file =
                out.join("steps")
                    .join(&name)
                    .join(format!("{:02}-{}.wav", n + 1, slug(&step.say)));
            write(
                &file,
                &engine::audition(&project, &sound.name, Some(n + 1))?,
            )?;
        }
    }

    let mix = engine::render(
        &project,
        &engine::Options {
            keep_tracks: true,
            ..Default::default()
        },
    )?;
    fs::create_dir_all(out.join("tracks"))?;
    for (name, audio) in &mix.tracks {
        write(
            &out.join("tracks").join(format!("{}.wav", slug(name))),
            audio,
        )?;
    }
    write(&out.join("loop.wav"), &mix.audio)?;
    println!(
        "{}: {:.1} s, {:.1} LUFS, peak {:.1} dBFS",
        project.name,
        mix.audio.len() as f32 / engine::SAMPLE_RATE as f32,
        loudness(&mix.audio)?,
        20.0 * dsp::peak(&mix.audio).log10()
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
