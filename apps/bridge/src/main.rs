//! The connector Claude runs. It passes messages between Claude and the app.

use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn app_path() -> io::Result<PathBuf> {
    let mut path = std::env::current_exe()?;
    path.set_file_name(format!("trancemakr{}", std::env::consts::EXE_SUFFIX));
    Ok(path)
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

#[tokio::main]
async fn main() {
    let result = match studio::link_file() {
        Some(file) => {
            studio::link::bridge(&file, start_app, tokio::io::stdin(), tokio::io::stdout()).await
        }
        None => Err(io::Error::other("cannot find your home folder")),
    };
    if let Err(e) = result {
        eprintln!("trancemakr-bridge: {e}");
        std::process::exit(1);
    }
    // A blocked read of standard input would otherwise keep the process alive.
    std::process::exit(0);
}
