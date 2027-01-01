//! Reading a track and matching sounds, tried on audio whose answers are known.

use serde_json::{json, Value};
use studio::player::Silent;
use studio::server::dispatch;
use studio::Session;

struct Studio(Session, std::path::PathBuf);

impl Studio {
    fn open(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("trancemakr-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("references")).unwrap();
        Self(
            Session::open(dir.clone(), Box::new(Silent::default())).unwrap(),
            dir,
        )
    }

    fn call(&mut self, tool: &str, mut args: Value) -> Result<String, String> {
        args["revision"] = self.0.view("")["revision"].clone();
        dispatch(&mut self.0, tool, args).map(|r| r.text)
    }

    fn ok(&mut self, tool: &str, args: Value) -> String {
        self.call(tool, args)
            .unwrap_or_else(|e| panic!("{tool}: {e}"))
    }

    fn reference(&self, name: &str, audio: &[[f32; 2]]) {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(self.1.join("references").join(name), spec).unwrap();
        for v in audio.iter().flatten() {
            w.write_sample(*v).unwrap();
        }
        w.finalize().unwrap();
    }
}

#[test]
fn a_track_with_known_answers_is_read_back() {
    let mut s = Studio::open("read");
    // Build a song whose tempo, key and shape are known.
    s.ok("open_project", json!({"name": "Known"}));
    for (name, note) in [("Kick", "A1"), ("Bass", "A1"), ("Pad", "A3")] {
        let (from, words) = match name {
            "Kick" => ("Sine", vec!["dive", "punchier"]),
            "Bass" => ("Sine", vec!["buzzy", "darker"]),
            _ => ("Sine", vec!["strings"]),
        };
        let words: Vec<Value> = words.iter().map(|w| json!({"word": w})).collect();
        s.ok(
            "create_sound",
            json!({"name": name, "from": from, "note": note, "said": name, "words": words}),
        );
    }
    s.ok("set_arrangement", json!({"tempo": 140, "sections": [
        {"name": "Intro", "bars": 16}, {"name": "Breakdown", "bars": 8}, {"name": "Drop", "bars": 16}]}));
    for section in ["Intro", "Drop"] {
        s.ok(
            "write_pattern",
            json!({"sound": "Kick", "section": section, "steps": ["x...x...x...x..."]}),
        );
    }
    s.ok(
        "write_pattern",
        json!({"sound": "Bass", "section": "Drop", "steps": ["..x...x...x...x."]}),
    );
    for section in ["Breakdown", "Drop"] {
        // A minor, F, C, G.
        let chords = [
            ["A3", "C4", "E4"],
            ["F3", "A3", "C4"],
            ["C4", "E4", "G4"],
            ["G3", "B3", "D4"],
        ];
        let mut notes = vec![json!([0, 64, "A3", 0.5])];
        for (bar, chord) in chords.iter().enumerate() {
            for n in chord {
                notes.push(json!([bar * 16, 16, n, 0.8]));
            }
        }
        s.ok(
            "write_pattern",
            json!({"sound": "Pad", "section": section, "every": 4, "notes": notes}),
        );
    }
    s.ok("export", json!({"formats": ["wav"]}));
    std::fs::copy(
        s.1.join("exports/Known - track (club).wav"),
        s.1.join("references/known.wav"),
    )
    .unwrap();

    let r: Value =
        serde_json::from_str(&s.ok("analyse_track", json!({"reference": "known.wav"}))).unwrap();
    println!("{r:#}");
    assert_eq!(r["tempo"], 140.0);
    assert_eq!(r["key"], "A minor");
    assert_eq!(r["kick"], "x...x...x...x...");
    assert!(
        r["first_bar"].as_f64().unwrap() < 0.05,
        "{}",
        r["first_bar"]
    );
    let shape: Vec<(String, u64)> = r["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["name"].as_str().unwrap().into(),
                p["bars"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        shape.iter().map(|p| p.1).collect::<Vec<_>>(),
        [16, 8, 16],
        "{shape:?}"
    );

    // Building from it is one change, and can be taken back.
    s.ok("open_project", json!({"name": "Copy"}));
    s.ok("build_from_track", json!({"reference": "known.wav"}));
    let v = s.0.view("");
    assert_eq!(v["tempo"], 140.0);
    assert_eq!(v["sections"].as_array().unwrap().len(), 3);
    assert_eq!(v["lanes"].as_array().unwrap().len(), 2);
    s.ok("play", json!({}));
    s.ok("undo", json!({}));
    assert_eq!(s.0.view("")["lanes"].as_array().unwrap().len(), 0);
}

#[test]
fn a_sound_is_matched_far_better_than_by_chance() {
    let mut s = Studio::open("match");
    s.ok("open_project", json!({"name": "Match"}));
    s.ok("create_sound", json!({"name": "Secret", "from": "Sine", "note": "A2", "beats": 2, "said": "x",
        "ops": [{"op": "wave", "wave": "saw"},
                {"op": "filter", "kind": "low", "from": 5000, "to": 300, "time": 0.25, "resonance": 0.3},
                {"op": "shape", "attack": 0.003, "decay": 0.4, "sustain": 0.2, "release": 0.1}]}));
    let project = |s: &Studio| {
        let text = std::fs::read_to_string(s.1.join("Match.trance.json")).unwrap();
        project::Project::from_json(&text).unwrap()
    };
    let secret = engine::single(&project(&s), "Secret").unwrap();
    s.reference("secret.wav", &secret);

    let started = std::time::Instant::now();
    let said = s.ok(
        "match_sound",
        json!({"reference": "secret.wav", "start": 0, "length": 1.0, "name": "Found"}),
    );
    println!("{said}\n{:?}", started.elapsed());
    let apart: f32 = said
        .split("closest, ")
        .nth(1)
        .and_then(|t| t.split(' ').next())
        .unwrap()
        .parse()
        .unwrap();
    assert!(apart < 5.0, "{said}");
    // Three versions to choose from, and choosing one changes the sound.
    assert_eq!(s.0.view("Found")["variations"].as_array().unwrap().len(), 3);
    s.ok("choose_variation", json!({"number": 2, "said": "that one"}));

    for (args, hint) in [
        (
            json!({"reference": "secret.wav", "start": 99, "length": 1, "name": "X"}),
            "seconds long",
        ),
        (
            json!({"reference": "secret.wav", "start": 0, "length": 9, "name": "X"}),
            "0.05 to 4",
        ),
        (
            json!({"reference": "../secret.wav", "start": 0, "length": 1, "name": "X"}),
            "references folder",
        ),
        (
            json!({"reference": "secret.wav", "start": 0, "length": 1, "name": "Found"}),
            "already",
        ),
    ] {
        let err = s.call("match_sound", args).unwrap_err();
        assert!(err.contains(hint), "{err}");
    }
}
