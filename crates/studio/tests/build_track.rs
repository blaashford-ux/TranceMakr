//! A whole track, built through the same calls Claude and the screen make.

use serde_json::{json, Value};
use studio::player::Silent;
use studio::server::dispatch;
use studio::Session;

struct Studio(Session);

impl Studio {
    fn open(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("trancemakr-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(Session::open(dir, Box::new(Silent::default())).unwrap())
    }

    fn call(&mut self, tool: &str, mut args: Value) -> Result<String, String> {
        args["revision"] = self.0.view("")["revision"].clone();
        dispatch(&mut self.0, tool, args).map(|r| r.text)
    }

    fn ok(&mut self, tool: &str, args: Value) -> String {
        self.call(tool, args)
            .unwrap_or_else(|e| panic!("{tool}: {e}"))
    }

    fn track(&mut self) -> Value {
        serde_json::from_str(&self.ok("get_track", json!({}))).unwrap()
    }
}

#[test]
fn from_nothing_to_an_arranged_track() {
    let mut s = Studio::open("track");
    s.ok("open_project", json!({"name": "Night"}));
    for (name, note, words) in [
        ("Kick", "A1", vec!["dive", "punchier"]),
        ("Bass", "A1", vec!["buzzy", "darker"]),
        ("Pad", "A3", vec!["swell", "spacious"]),
    ] {
        let words: Vec<Value> = words.iter().map(|w| json!({"word": w})).collect();
        s.ok(
            "create_sound",
            json!({"name": name, "from": "Sine", "note": note, "said": name, "words": words}),
        );
    }
    s.ok(
        "set_arrangement",
        json!({"sections": [
        {"name": "Intro", "bars": 8, "energy": 3},
        {"name": "Break", "bars": 8, "energy": 2},
        {"name": "Drop", "bars": 8, "energy": 10}]}),
    );
    for section in ["Intro", "Drop"] {
        s.ok(
            "write_pattern",
            json!({"sound": "Kick", "section": section, "steps": ["x...x...x...x..."]}),
        );
    }
    s.ok(
        "write_pattern",
        json!({"sound": "Bass", "section": "Drop", "steps": ["..x-..x-..x-..x-"]}),
    );
    s.ok(
        "write_pattern",
        json!({"sound": "Pad", "section": "Break", "every": 4,
        "notes": [[0, 32, "A3", 0.8], [0, 32, "C4", 0.8], [32, 32, "F3", 0.8]]}),
    );
    s.ok(
        "set_mix",
        json!({"sound": "Pad", "level_db": -12, "pan": 0.2}),
    );
    s.ok(
        "automate",
        json!({"section": "Break", "what": "lowpass", "from": 300, "to": 12000}),
    );
    for kind in ["riser", "roll", "reverse", "impact", "fall"] {
        s.ok("add_transition", json!({"kind": kind, "into": "Drop"}));
    }
    let t = s.track();
    assert_eq!(t["bars"], 24);
    assert_eq!(t["lanes"].as_array().unwrap().len(), 8, "{t}");

    s.ok("play", json!({"section": "Drop"}));
    s.ok("play", json!({}));
    s.ok("play", json!({"before": true}));
    let saved = s.ok("export", json!({}));
    assert!(
        saved.contains("Night - track (club).wav") && saved.contains(".mp3"),
        "{saved}"
    );

    // Renaming keeps what plays there; removing drops it.
    s.ok(
        "set_arrangement",
        json!({"sections": [
        {"name": "Opening", "was": "Intro", "bars": 16},
        {"name": "Drop", "bars": 8}]}),
    );
    let t = s.track();
    let text = t.to_string();
    assert!(text.contains("Opening") && !text.contains("Break"), "{t}");
    s.ok("undo", json!({}));
    assert_eq!(s.track()["bars"], 24);
}

#[test]
fn mistakes_in_a_track_are_explained() {
    let mut s = Studio::open("mistakes");
    s.ok("open_project", json!({"name": "Oops"}));
    for (tool, args, hint) in [
        (
            "write_pattern",
            json!({"sound": "Sine", "section": "Chorus", "steps": ["x..............."]}),
            "Sections: Loop",
        ),
        (
            "write_pattern",
            json!({"sound": "Sine", "section": "Loop", "steps": ["x..."]}),
            "16 steps",
        ),
        (
            "write_pattern",
            json!({"sound": "Sine", "section": "Loop"}),
            "either",
        ),
        (
            "write_pattern",
            json!({"sound": "Sine", "section": "Loop", "notes": [[99, 1, "A3", 1]]}),
            "outside",
        ),
        (
            "add_transition",
            json!({"kind": "riser", "into": "Loop"}),
            "very start",
        ),
        ("play", json!({}), "empty"),
        (
            "set_mix",
            json!({"sound": "Sine", "level_db": 0}),
            "not in the track",
        ),
        (
            "set_arrangement",
            json!({"sections": [{"name": "A", "bars": 900}]}),
            "bars",
        ),
        ("set_arrangement", json!({"sections": []}), "at least one"),
    ] {
        let err = s.call(tool, args).unwrap_err();
        assert!(err.contains(hint), "{tool}: {err}");
    }
}

#[test]
fn an_older_project_without_sections_still_opens() {
    let old = r#"{"version":1,"name":"Old","bpm":138,"bars":4,
        "sounds":[{"name":"Sine","note":"A3","steps":[]}],
        "tracks":[{"sound":"Sine","level_db":-6,"parts":[{"from":1,"to":4,"notes":[[0,4,"A3",1]]}]}]}"#;
    let p = project::Project::from_json(old).unwrap();
    assert_eq!(p.sections[0].name, "Loop");
    assert_eq!(p.part_bars(&p.tracks[0].parts[0]), Some((1, 4)));
}
