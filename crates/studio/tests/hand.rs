//! The screen: every control Claude can set can be set by hand.

use engine::patch::Patch;
use project::{Block, Op, Project};
use studio::player::Silent;
use studio::session::{HandSet, SetBlock};
use studio::Session;

const SCREEN: &str = include_str!("../../../apps/desktop/ui/index.html");

fn session(tag: &str) -> Session {
    let dir = std::env::temp_dir().join(format!("trancemakr-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Session::open(dir, Box::new(Silent::default())).unwrap()
}

fn set(s: &mut Session, op: Op) -> Result<u64, String> {
    let revision = s.view("Lead")["revision"].as_u64().unwrap();
    s.hand_set(HandSet {
        sound: "Lead".into(),
        op,
        revision,
    })
}

fn steps(s: &Session) -> usize {
    s.view("Lead")["steps"].as_array().unwrap().len()
}

#[test]
fn the_screen_has_a_control_for_every_setting() {
    for op in Patch::default().settings() {
        op.check().unwrap();
        let v = serde_json::to_value(&op).unwrap();
        let name = v["op"].as_str().unwrap();
        for field in v.as_object().unwrap().keys().filter(|k| *k != "op") {
            let id = format!("\"{name}.{field}\"");
            assert!(SCREEN.contains(&id), "no control for {id}");
        }
    }
    assert!(SCREEN.contains("\"reverse.on\""));
}

#[test]
fn settings_describe_the_sound_exactly() {
    let project = Project::from_json(include_str!("../../../projects/one-wave.json")).unwrap();
    for sound in &project.sounds {
        let patch = Patch::of(&project, &sound.name, None).unwrap();
        let mut copy = Patch::default();
        patch.settings().iter().for_each(|op| copy.apply(op));
        if patch.reversed() {
            copy.apply(&Op::Reverse);
        }
        assert_eq!(format!("{copy:?}"), format!("{patch:?}"), "{}", sound.name);
    }
}

#[test]
fn nudging_one_control_is_a_single_change() {
    let mut s = session("nudge");
    let start = steps(&s);
    for amount in [0.2, 0.5, 0.9] {
        set(&mut s, Op::Drive { amount }).unwrap();
    }
    assert_eq!(steps(&s), start + 1);
    set(&mut s, Op::Pump { depth: 0.1 }).unwrap();
    assert_eq!(steps(&s), start + 2);
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(steps(&s), start);
    s.redo().unwrap();
    assert_eq!(s.view("Lead")["controls"][10]["amount"], 0.9f32 as f64);
}

#[test]
fn stale_or_impossible_changes_are_refused() {
    let mut s = session("stale");
    let stale = HandSet {
        sound: "Lead".into(),
        op: Op::Drive { amount: 1.0 },
        revision: 0,
    };
    assert!(s.hand_set(stale).unwrap_err().contains("has changed"));
    assert!(set(&mut s, Op::Drive { amount: 99.0 }).is_err());
}

#[test]
fn a_block_can_be_switched_off_and_back() {
    let mut s = session("block");
    let before = s.view("Lead")["controls"].clone();
    for on in [false, true] {
        let revision = s.view("Lead")["revision"].as_u64().unwrap();
        s.set_block(SetBlock {
            sound: "Lead".into(),
            block: Block::Space,
            on,
            revision,
        })
        .unwrap();
        assert_eq!(s.view("Lead")["controls"] == before, on);
    }
}

#[test]
fn a_damaged_project_does_not_stop_the_app() {
    let dir = std::env::temp_dir().join(format!("trancemakr-damaged-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("One wave.trance.json"), "{ half a fil").unwrap();
    let s = Session::open(dir.clone(), Box::new(Silent::default())).unwrap();
    assert_eq!(s.view("Kick")["selected"], "Kick");
    assert!(dir.join("One wave.trance.damaged").exists());
}
