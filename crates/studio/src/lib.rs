//! Everything the app does, without the window: the open project, its history,
//! the tools Claude uses, playback and the local link.

pub mod claude;
mod flac;
pub mod link;
pub mod player;
pub mod proxy;
pub mod server;
pub mod session;

pub use session::Session;

use std::sync::{Arc, Mutex, MutexGuard};

pub type Shared = Arc<Mutex<Session>>;

/// A panic in one request must not leave the app unusable.
pub fn lock(shared: &Shared) -> MutexGuard<'_, Session> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

use std::path::PathBuf;

/// Where the app publishes how to reach it. In the home folder because Windows
/// may redirect AppData for programs started by a packaged app such as Claude.
pub fn link_file() -> Option<PathBuf> {
    Some(dirs::home_dir()?.join(".trancemakr").join("link.json"))
}

/// Where the app records its own location, so the connector can open it.
pub fn app_path_file() -> Option<PathBuf> {
    Some(dirs::home_dir()?.join(".trancemakr").join("app.txt"))
}

/// Where songs and exports are kept.
pub fn projects_dir() -> Option<PathBuf> {
    Some(
        dirs::document_dir()
            .or_else(dirs::home_dir)?
            .join("TranceMakr"),
    )
}
