//! The connector Claude runs. It opens TranceMakr only when Claude uses it.

use rmcp::ServiceExt;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use studio::proxy::Proxy;

/// Where the installed app said it was the last time it ran.
fn app_path() -> io::Result<PathBuf> {
    let missing = || io::Error::other("Install TranceMakr and open it once, then try again.");
    let file = studio::app_path_file().ok_or_else(missing)?;
    let path = PathBuf::from(std::fs::read_to_string(file).map_err(|_| missing())?.trim());
    if path.is_file() {
        Ok(path)
    } else {
        Err(missing())
    }
}

fn start_app() -> io::Result<()> {
    let mut command = Command::new(app_path()?);
    // The app must not touch this process's input or output: they carry messages.
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    command.spawn().map(drop)
}

async fn run() -> io::Result<()> {
    let link =
        studio::link_file().ok_or_else(|| io::Error::other("cannot find your home folder"))?;
    let service = Proxy::new(link, start_app)
        .serve(rmcp::transport::io::stdio())
        .await
        .map_err(io::Error::other)?;
    service.waiting().await.map_err(io::Error::other)?;
    Ok(())
}

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("trancemakr-bridge: {e}");
        std::process::exit(1);
    }
    // A blocked read of standard input would otherwise keep the process alive.
    std::process::exit(0);
}
