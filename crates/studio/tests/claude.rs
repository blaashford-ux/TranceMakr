//! Writing Claude Desktop's settings must never lose what is already there.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use studio::claude::{connect, folders};

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("trancemakr-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn settings(folder: &Path) -> Value {
    let text = fs::read_to_string(folder.join("claude_desktop_config.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn both_the_usual_and_the_store_copies_are_written() {
    let root = temp("claude-both");
    let (roaming, local) = (root.join("Roaming"), root.join("Local"));
    let usual = roaming.join("Claude");
    let store = local.join("Packages/Claude_abc123/LocalCache/Roaming/Claude");
    fs::create_dir_all(&usual).unwrap();
    fs::create_dir_all(store.join("Claude Extensions/local.mcpb.x.trancemakr")).unwrap();
    let original = r#"{"preferences":{"a":1},"mcpServers":{"other":{"command":"x"}}}"#;
    fs::write(store.join("claude_desktop_config.json"), original).unwrap();

    let found = folders(&roaming, &local);
    assert_eq!(found, [store.clone(), usual.clone()]);
    let bridge = root.join("Program Files").join("trancemakr-bridge.exe");
    let said = connect(&found, &bridge).unwrap();
    assert!(said.contains("old TranceMakr extension"), "{said}");

    for folder in &found {
        let s = settings(folder);
        assert_eq!(
            s["mcpServers"]["trancemakr"]["command"],
            bridge.to_str().unwrap()
        );
    }
    let s = settings(&store);
    assert_eq!(s["preferences"]["a"], 1);
    assert_eq!(s["mcpServers"]["other"]["command"], "x");
    let kept = store.join("claude_desktop_config.json.before-trancemakr");
    assert_eq!(fs::read_to_string(kept).unwrap(), original);
    // Pressing again changes nothing of substance.
    connect(&found, &bridge).unwrap();
    assert_eq!(settings(&store), s);
}

#[test]
fn a_damaged_file_stops_everything_and_a_missing_one_is_made() {
    let root = temp("claude-bad");
    let good = root.join("new/Claude");
    let bad = root.join("bad");
    fs::create_dir_all(&bad).unwrap();
    fs::write(bad.join("claude_desktop_config.json"), "{oops").unwrap();
    let err = connect(&[good.clone(), bad.clone()], Path::new("b.exe")).unwrap_err();
    assert!(err.contains("left alone"), "{err}");
    assert!(!good.exists());
    let text = fs::read_to_string(bad.join("claude_desktop_config.json")).unwrap();
    assert_eq!(text, "{oops");

    // Nothing of Claude's there yet: the usual place is created.
    let found = folders(&root.join("new"), &root.join("nowhere"));
    connect(&found, Path::new("b.exe")).unwrap();
    assert!(settings(&good)["mcpServers"]["trancemakr"].is_object());
}
