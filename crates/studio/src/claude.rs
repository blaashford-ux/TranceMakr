//! Adding TranceMakr to Claude Desktop, by way of its settings file.

use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

const FILE: &str = "claude_desktop_config.json";

/// Every folder Claude Desktop on Windows may keep its settings in. `roaming`
/// is %APPDATA% and `local` is %LOCALAPPDATA%. The Store-style package sees
/// its own copy of %APPDATA%, so both are written.
pub fn folders(roaming: &Path, local: &Path) -> Vec<PathBuf> {
    let subfolders = |of: PathBuf| {
        fs::read_dir(of)
            .into_iter()
            .flatten()
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.to_lowercase().starts_with("claude_"))
            })
            .collect::<Vec<_>>()
    };
    let mut found: Vec<PathBuf> = subfolders(local.join("Packages"))
        .into_iter()
        .map(|p| p.join("LocalCache").join("Roaming").join("Claude"))
        .chain(subfolders(local.join("Claude-Data")))
        .filter(|p| p.is_dir())
        .collect();
    let usual = roaming.join("Claude");
    if usual.is_dir() || found.is_empty() {
        found.push(usual);
    }
    found
}

/// The settings with TranceMakr added, leaving everything else as it was.
fn with_server(text: &str, bridge: &Path) -> Result<String, String> {
    let text = text.trim_start_matches('\u{feff}').trim();
    let mut settings: Value = if text.is_empty() {
        Value::Object(Map::new())
    } else {
        serde_json::from_str(text).map_err(|e| e.to_string())?
    };
    let servers = settings
        .as_object_mut()
        .ok_or("it is not a settings object")?
        .entry("mcpServers")
        .or_insert_with(|| json!({}));
    servers
        .as_object_mut()
        .ok_or("its mcpServers entry is not a list of servers")?
        .insert("trancemakr".into(), json!({"command": bridge, "args": []}));
    serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())
}

/// Point Claude at `bridge`. Returns what to tell the person.
pub fn connect(folders: &[PathBuf], bridge: &Path) -> Result<String, String> {
    let mut old_extension = false;
    let mut changes = Vec::new();
    // Read everything first, so a damaged file means nothing is changed.
    for folder in folders {
        let file = folder.join(FILE);
        let before = match fs::read_to_string(&file) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("cannot read {}: {e}", file.display())),
        };
        let after = with_server(before.as_deref().unwrap_or(""), bridge).map_err(|e| {
            format!(
                "Claude's settings file is damaged, so it was left alone ({}): {e}",
                file.display()
            )
        })?;
        changes.push((file, before, after));
        old_extension |= fs::read_dir(folder.join("Claude Extensions"))
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .to_lowercase()
                    .contains("trancemakr")
            });
    }
    for (file, before, after) in changes {
        let fail = |e: std::io::Error| format!("cannot write {}: {e}", file.display());
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder).map_err(fail)?;
        }
        if let Some(before) = before {
            fs::write(file.with_extension("json.before-trancemakr"), before).map_err(fail)?;
        }
        let new = file.with_extension("json.new");
        fs::write(&new, after).map_err(fail)?;
        fs::rename(&new, &file).map_err(fail)?;
    }
    let mut said = "Added to Claude. Now quit Claude completely (right-click its icon by the \
                    clock, then Quit), press this button once more, and open Claude."
        .to_string();
    if old_extension {
        said += " Also remove the old TranceMakr extension in Claude under Settings, Extensions.";
    }
    Ok(said)
}
