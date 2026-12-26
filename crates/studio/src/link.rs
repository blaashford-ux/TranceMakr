//! The private connection between Claude's connector and the running app.
//! It listens on this computer only and requires a secret kept in a user file.

use crate::server::Server;
use crate::Shared;
use rmcp::ServiceExt;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Serialize, Deserialize)]
struct Address {
    port: u16,
    token: String,
}

fn secret() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// App side: publish the address in `file` and serve connectors forever.
pub async fn serve(shared: Shared, file: &Path) -> io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let address = Address {
        port: listener.local_addr()?.port(),
        token: secret()?,
    };
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(file, serde_json::to_vec(&address)?)?;
    loop {
        let (stream, _) = listener.accept().await?;
        let shared = shared.clone();
        let token = address.token.clone();
        tokio::spawn(async move {
            if let Err(e) = session(stream, shared, &token).await {
                eprintln!("connector: {e}");
            }
        });
    }
}

async fn session(mut stream: TcpStream, shared: Shared, token: &str) -> io::Result<()> {
    let mut given = vec![0u8; token.len() + 1];
    tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut given)).await??;
    // Compare every byte, so timing says nothing about the secret.
    let wrong = given
        .iter()
        .zip(token.bytes().chain(*b"\n"))
        .fold(0u8, |d, (a, b)| d | (a ^ b));
    if wrong != 0 {
        return Err(io::Error::other(
            "refused a connection with the wrong secret",
        ));
    }
    let service = Server(shared)
        .serve(stream.into_split())
        .await
        .map_err(io::Error::other)?;
    service.waiting().await.map_err(io::Error::other)?;
    Ok(())
}

async fn connect(file: &Path) -> Option<TcpStream> {
    let address: Address = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    let mut stream = TcpStream::connect(("127.0.0.1", address.port)).await.ok()?;
    let line = format!("{}\n", address.token);
    stream.write_all(line.as_bytes()).await.ok()?;
    Some(stream)
}

/// Connector side: join `input`/`output` to the app, starting it if needed.
pub async fn bridge(
    file: &Path,
    start_app: impl FnOnce() -> io::Result<()>,
    mut input: impl AsyncRead + Unpin,
    mut output: impl AsyncWrite + Unpin,
) -> io::Result<()> {
    let stream = match connect(file).await {
        Some(stream) => stream,
        None => {
            start_app()?;
            let mut found = None;
            for _ in 0..80 {
                tokio::time::sleep(Duration::from_millis(250)).await;
                found = connect(file).await;
                if found.is_some() {
                    break;
                }
            }
            found.ok_or_else(|| {
                io::Error::other("TranceMakr did not start. Open it and try again.")
            })?
        }
    };
    let (mut from_app, mut to_app) = stream.into_split();
    tokio::select! {
        r = tokio::io::copy(&mut input, &mut to_app) => { r?; }
        r = tokio::io::copy(&mut from_app, &mut output) => { r?; }
    }
    Ok(())
}
