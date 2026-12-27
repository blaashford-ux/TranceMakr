//! Pattern ideas, styles, remembered taste, the vocoder and MIDI.

use serde_json::{json, Value};
use studio::player::Silent;
use studio::server::dispatch;
use studio::Session;

struct Studio(Session, std::path::PathBuf);

impl Studio {
    fn open(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("trancemakr-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let session = Session::open(dir.clone(), Box::new(Silent::default())).unwrap();
        let mut studio = Self(session, dir);
        studio.ok("open_project", json!({"name": "Blank"}));
        studio
    }

    fn call(&mut self, tool: &str, mut args: Value) -> Result<String, String> {
        args["revision"] = self.0.view("")["revision"].clone();
        dispatch(&mut self.0, tool, args).map(|r| r.text)
    }

    fn ok(&mut self, tool: &str, args: Value) -> String {
        self.call(tool, args)
            .unwrap_or_else(|e| panic!("{tool}: {e}"))
    }

    fn pattern(&mut self) -> Value {
        let text = self.ok("get_pattern", json!({"sound": "Sine", "section": "Drop"}));
        serde_json::from_str(&text).unwrap()
    }
}

#[test]
fn every_idea_stays_in_key_and_differs_from_the_last() {
    let mut s = Studio::open("ideas");
    s.ok("lay_out", json!({"style": "psy"}));
    let track: Value = serde_json::from_str(&s.ok("get_track", json!({}))).unwrap();
    assert_eq!(track["tempo"], 142.0);
    assert_eq!(track["sections"].as_array().unwrap().len(), 6);
    // A short drop keeps the test quick.
    s.ok(
        "set_arrangement",
        json!({"sections": [{"name": "Drop", "bars": 4}]}),
    );
    let scale = ["F#", "G#", "A", "B", "C#", "D", "E"];
    for kind in ["bass", "chords", "arpeggio", "melody"] {
        let mut seen = Vec::new();
        for idea in 1..=3 {
            for progression in 1..=4 {
                s.ok(
                    "suggest_pattern",
                    json!({"sound": "Sine", "section": "Drop", "kind": kind, "key": "F# minor",
                           "idea": idea, "progression": progression, "style": "psy"}),
                );
                for note in s.pattern()[0]["notes"].as_array().unwrap() {
                    let name = note[2].as_str().unwrap().trim_end_matches(char::is_numeric);
                    assert!(scale.contains(&name), "{kind}: {name} is not in F# minor");
                }
            }
            seen.push(s.pattern().to_string());
        }
        assert!(seen[0] != seen[1], "{kind} ideas repeat");
    }
    // The key is remembered, and a bad one is explained.
    assert_eq!(s.0.view("")["key"], "F# minor");
    let bad = s.call(
        "suggest_pattern",
        json!({"sound": "Sine", "section": "Drop", "kind": "bass", "key": "H sharp"}),
    );
    assert!(bad.unwrap_err().contains("A minor"));
}

#[test]
fn taste_is_learnt_and_can_be_forgotten() {
    let mut s = Studio::open("taste");
    for _ in 0..2 {
        s.ok(
            "shape_sound",
            json!({"sound": "Sine", "said": "x", "words": [{"word": "darker"}]}),
        );
    }
    s.ok("remember", json!({"note": "likes dry basses"}));
    let text = s.ok("get_project", json!({}));
    assert!(
        text.contains("likes dry basses") && text.contains("darker"),
        "{text}"
    );
    // It follows them to another project, which it does not show up as.
    s.ok("open_project", json!({"name": "Other"}));
    assert!(s.ok("get_project", json!({})).contains("likes dry basses"));
    assert!(!s.ok("list_projects", json!({})).contains("taste"));
    s.ok(
        "remember",
        json!({"note": "likes dry basses", "forget": true}),
    );
    assert!(!s.ok("get_project", json!({})).contains("likes dry basses"));
}

#[test]
fn a_sound_can_be_shaped_by_another() {
    let mut s = Studio::open("vocoder");
    s.ok(
        "create_sound",
        json!({"name": "Talker", "from": "Sine", "said": "x",
        "words": [{"word": "talking"}]}),
    );
    s.ok(
        "create_sound",
        json!({"name": "Pad", "from": "Sine", "said": "x",
        "words": [{"word": "buzzy"}, {"word": "thicker"}]}),
    );
    let project = |s: &Studio| {
        let text = std::fs::read_to_string(s.1.join("Blank.trance.json"));
        project::Project::from_json(&text.unwrap()).unwrap()
    };
    let before = engine::single(&project(&s), "Pad").unwrap();
    let shape = |s: &mut Studio, with: &str| {
        s.ok(
            "set_controls",
            json!({"sound": "Pad", "said": "x",
            "ops": [{"op": "vocode", "with": with, "mix": 1.0}]}),
        )
    };
    shape(&mut s, "Talker");
    let after = engine::single(&project(&s), "Pad").unwrap();
    assert!(after != before && after.iter().flatten().all(|v| v.is_finite()));
    assert!(dsp::peak(&after) > 0.02);
    // The shaper cannot be removed from under it.
    let err = s
        .call("delete_sound", json!({"sound": "Talker"}))
        .unwrap_err();
    assert!(err.contains("shaped by"), "{err}");
    // Shaped by each other, or by itself, still ends.
    s.ok(
        "set_controls",
        json!({"sound": "Talker", "said": "x",
        "ops": [{"op": "vocode", "with": "Pad", "mix": 1.0}]}),
    );
    engine::single(&project(&s), "Pad").unwrap();
    shape(&mut s, "Pad");
    engine::single(&project(&s), "Pad").unwrap();
    let missing = s.call(
        "set_controls",
        json!({"sound": "Pad", "said": "x",
        "ops": [{"op": "vocode", "with": "Nobody", "mix": 1.0}]}),
    );
    assert!(missing.is_err());
}

#[test]
fn the_notes_export_as_midi() {
    let mut s = Studio::open("midi");
    s.ok("lay_out", json!({"style": "uplifting"}));
    s.ok(
        "suggest_pattern",
        json!({"sound": "Sine", "section": "Drop", "kind": "chords"}),
    );
    let said = s.ok("export", json!({"formats": ["midi"]}));
    assert!(said.contains("notes.mid"), "{said}");
    let bytes = std::fs::read(s.1.join("exports").join("Blank - notes.mid")).unwrap();
    // Header: format 1, two tracks (tempo and markers, then the sound).
    assert_eq!(&bytes[..14], b"MThd\0\0\0\x06\0\x01\0\x02\x01\xe0");
    let mut at = 14;
    let mut tracks = 0;
    while at < bytes.len() {
        assert_eq!(&bytes[at..at + 4], b"MTrk");
        let len = u32::from_be_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        assert_eq!(&bytes[at + 8 + len - 3..at + 8 + len], [0xFF, 0x2F, 0]);
        at += 8 + len;
        tracks += 1;
    }
    assert_eq!(tracks, 2);
    // 32 bars of the drop: 8 passes of 4 chords of 3 notes.
    assert_eq!(bytes.iter().filter(|&&b| b == 0x90).count(), 96);
}
