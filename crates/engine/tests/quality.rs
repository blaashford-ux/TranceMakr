use dsp::osc::Tables;
use engine::{audition, patch::Patch, render, voice, Options, CEILING, SAMPLE_RATE};
use project::{Op, Project, Wave};
use rustfft::{num_complex::Complex, FftPlanner};

fn demo() -> Project {
    Project::from_json(include_str!("../../../projects/one-wave.json")).unwrap()
}

/// Magnitude spectrum of a steady stretch of `signal` (Blackman-Harris window).
fn spectrum(signal: &[f32]) -> Vec<f32> {
    const N: usize = 1 << 15;
    let start = 4800;
    let mut buf: Vec<Complex<f32>> = (0..N)
        .map(|i| {
            let x = std::f32::consts::TAU * i as f32 / N as f32;
            let w =
                0.35875 - 0.48829 * x.cos() + 0.14128 * (2.0 * x).cos() - 0.01168 * (3.0 * x).cos();
            Complex::new(signal[start + i] * w, 0.0)
        })
        .collect();
    FftPlanner::new().plan_fft_forward(N).process(&mut buf);
    buf[..N / 2].iter().map(|c| c.norm()).collect()
}

fn held(patch: &Patch, note: f32) -> Vec<f32> {
    voice::render(patch, &Tables::default(), note, 1.0, 1.0, SAMPLE_RATE)
        .iter()
        .map(|s| s[0])
        .collect()
}

/// Loudest thing that is not a harmonic of the note, relative to the note, in dB.
fn worst_alias(signal: &[f32], hz: f32) -> f32 {
    let spec = spectrum(signal);
    let bin_hz = SAMPLE_RATE as f32 / (spec.len() * 2) as f32;
    let fundamental = spec.iter().fold(0.0f32, |m, v| m.max(*v));
    let other = spec
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            let f = *i as f32 * bin_hz;
            let nearest = (f / hz).round().max(0.0) * hz;
            f > 20.0 && (f - nearest).abs() > 8.0 * bin_hz
        })
        .fold(0.0f32, |m, (_, v)| m.max(*v));
    20.0 * (other / fundamental).log10()
}

#[test]
fn bright_waves_do_not_alias_up_to_c6() {
    for wave in [Wave::Sine, Wave::Saw, Wave::Square] {
        for drive in [0.0, 0.35] {
            for note in [33.0, 57.0, 69.0, 84.0] {
                let mut patch = Patch::default();
                patch.apply(&Op::Wave { wave });
                patch.apply(&Op::Drive { amount: drive });
                let hz = dsp::midi_to_hz(note);
                let level = worst_alias(&held(&patch, note), hz);
                assert!(
                    level < -60.0,
                    "{wave:?} drive {drive} note {note}: {level:.1} dB"
                );
            }
        }
    }
}

#[test]
fn tuning_is_within_one_cent() {
    for note in [33.0, 69.0, 96.0] {
        let audio = held(&Patch::default(), note);
        let steady = &audio[4800..43200];
        let ups: Vec<f32> = steady
            .windows(2)
            .enumerate()
            .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
            .map(|(i, w)| i as f32 + w[0] / (w[0] - w[1]))
            .collect();
        let hz = (ups.len() - 1) as f32 * SAMPLE_RATE as f32 / (ups[ups.len() - 1] - ups[0]);
        let cents = 1200.0 * (hz / dsp::midi_to_hz(note)).log2();
        assert!(cents.abs() < 1.0, "note {note} is {cents:.2} cents out");
    }
}

#[test]
fn every_sound_starts_and_ends_silently_and_stays_in_range() {
    let project = demo();
    for sound in &project.sounds {
        let patch = Patch::of(&project, &sound.name, None).unwrap();
        let note = project::note_number(&sound.note).unwrap();
        let audio = voice::render(&patch, &Tables::default(), note, 0.5, 1.0, SAMPLE_RATE);
        let p = dsp::peak(&audio);
        assert!(
            p.is_finite() && p > 0.01,
            "{} is silent or broken",
            sound.name
        );
        for end in [audio[0], audio[audio.len() - 1]] {
            assert!(
                end[0].abs() < 0.01 * p && end[1].abs() < 0.01 * p,
                "{} clicks",
                sound.name
            );
        }
    }
}

#[test]
fn every_step_changes_the_sound() {
    let project = demo();
    for sound in &project.sounds {
        for n in 2..=sound.steps.len() {
            let before = audition(&project, &sound.name, Some(n - 1)).unwrap();
            let after = audition(&project, &sound.name, Some(n)).unwrap();
            assert!(before != after, "{}: step {n} did nothing", sound.name);
        }
    }
}

#[test]
fn every_sound_descends_from_the_sine() {
    let project = demo();
    for sound in &project.sounds {
        assert_eq!(project.lineage(&sound.name).unwrap()[0].name, "Sine");
    }
}

#[test]
fn loop_is_repeatable_and_never_clips() {
    let project = demo();
    let a = render(&project, &Options::default()).unwrap().audio;
    let b = render(&project, &Options::default()).unwrap().audio;
    assert_eq!(a, b);
    assert!(a.iter().flatten().all(|v| v.is_finite()));
    assert!(dsp::peak(&a) <= CEILING + 1e-4);
}

#[test]
fn bad_projects_are_explained() {
    let mut project = demo();
    project.sounds[0].from = Some("Kick".into());
    assert!(project
        .lineage("Kick")
        .unwrap_err()
        .contains("descends from itself"));
    assert!(project::note_number("H2").is_err());
}

fn rms(audio: &[[f32; 2]]) -> f32 {
    (audio.iter().map(|s| s[0] * s[0] + s[1] * s[1]).sum::<f32>() / (2 * audio.len()) as f32).sqrt()
}

#[test]
fn a_section_sounds_the_same_alone_as_in_the_whole_track() {
    let project = demo();
    let whole = render(&project, &Options::default()).unwrap().audio;
    let drop = Options {
        bars: Some((9, 16)),
        ..Default::default()
    };
    let part = render(&project, &drop).unwrap().audio;
    let at = (8.0 * 240.0 / project.bpm * SAMPLE_RATE as f32) as usize;
    let difference = 20.0 * (rms(&part) / rms(&whole[at..at + part.len()])).log10();
    assert!(difference.abs() < 0.3, "{difference:.2} dB apart");
}

#[test]
fn ramps_and_sections_move_the_music() {
    let mut project = demo();
    let drop = |p: &Project| {
        let options = Options {
            bars: Some((9, 16)),
            ..Default::default()
        };
        render(p, &options).unwrap().audio
    };
    let before = rms(&drop(&project));
    for t in &mut project.tracks {
        t.ramps.push(project::Ramp {
            section: "Drop".into(),
            what: project::Automate::Level,
            from: -20.0,
            to: -20.0,
        });
    }
    assert!(rms(&drop(&project)) < before * 0.3);

    // Lengthening the build moves the drop's parts along with it.
    project.sections[0].bars = 12;
    assert_eq!(project.total_bars(), 20);
    let part = project.tracks[0].parts[0].clone();
    assert_eq!(project.part_bars(&part), Some((13, 20)));
}
