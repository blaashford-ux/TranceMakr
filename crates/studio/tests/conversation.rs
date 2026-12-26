//! Scripted conversations, through the same connection Claude uses.

use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::{RoleClient, RunningService};
use rmcp::ServiceExt;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use studio::player::Silent;
use studio::proxy::Proxy;
use studio::server::Server;
use studio::{Session, Shared};

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("trancemakr-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn session(dir: PathBuf) -> Shared {
    Arc::new(Mutex::new(
        Session::open(dir, Box::new(Silent::default())).unwrap(),
    ))
}

async fn connect(shared: Shared) -> RunningService<RoleClient, ()> {
    let (client, server) = tokio::io::duplex(1 << 20);
    tokio::spawn(async move {
        let s = Server(shared).serve(server).await.unwrap();
        let _ = s.waiting().await;
    });
    ().serve(client).await.unwrap()
}

async fn call(c: &RunningService<RoleClient, ()>, name: &str, args: Value) -> (bool, String) {
    let params = CallToolRequestParams::new(name.to_string())
        .with_arguments(args.as_object().unwrap().clone());
    let r: CallToolResult = c.call_tool(params).await.unwrap();
    let text = r
        .content
        .iter()
        .filter_map(|b| b.as_text().map(|t| t.text.clone()))
        .collect::<Vec<_>>()
        .join("\n");
    (r.is_error == Some(true), text)
}

async fn revision(c: &RunningService<RoleClient, ()>) -> u64 {
    let (_, text) = call(c, "get_project", json!({})).await;
    serde_json::from_str::<Value>(&text).unwrap()["revision"]
        .as_u64()
        .unwrap()
}

#[tokio::test]
async fn from_a_bare_tone_to_a_kick_and_a_chopped_lead() {
    let dir = folder("talk");
    let c = connect(session(dir.clone())).await;
    assert!(c.list_all_tools().await.unwrap().len() >= 19);

    let (err, text) = call(&c, "open_project", json!({"name": "Mine"})).await;
    assert!(!err, "{text}");
    let (err, text) = call(
        &c,
        "create_sound",
        json!({"name": "Kick", "from": "Sine", "note": "A1", "said": "a thump",
               "words": [{"word": "dive"}, {"word": "punchier", "amount": "a lot"}]}),
    )
    .await;
    assert!(!err, "{text}");
    let (err, text) = call(
        &c,
        "create_sound",
        json!({"name": "Lead", "from": "Sine", "beats": 4, "said": "a big chopped thing",
               "words": [{"word": "buzzy"}, {"word": "thicker"}, {"word": "gallop"}]}),
    )
    .await;
    assert!(!err, "{text}");

    let rev = revision(&c).await;
    let (err, text) = call(
        &c,
        "shape_sound",
        json!({"sound": "Lead", "said": "warmer", "words": [{"word": "warmer"}], "revision": rev}),
    )
    .await;
    assert!(!err && !text.contains("Warning"), "{text}");

    // The window and Claude share one project: an edit made from a stale view is refused.
    let (err, text) = call(
        &c,
        "shape_sound",
        json!({"sound": "Lead", "said": "x", "words": [{"word": "darker"}], "revision": rev}),
    )
    .await;
    assert!(err && text.contains("has changed"), "{text}");

    let (err, text) = call(&c, "undo", json!({})).await;
    assert!(!err && text.contains("warmer"), "{text}");

    let reply = c
        .call_tool(
            CallToolRequestParams::new("analyze")
                .with_arguments(json!({"sound": "Kick"}).as_object().unwrap().clone()),
        )
        .await
        .unwrap();
    assert!(reply.content.iter().any(|b| b.as_image().is_some()));

    let (err, text) = call(
        &c,
        "make_variations",
        json!({"sound": "Lead", "variations": [
            {"label": "airier", "words": [{"word": "spacious"}]},
            {"label": "sharper", "words": [{"word": "brighter"}]}]}),
    )
    .await;
    assert!(!err, "{text}");
    let (err, text) = call(
        &c,
        "choose_variation",
        json!({"number": 2, "said": "the second"}),
    )
    .await;
    assert!(!err && text.contains("sharper"), "{text}");
    let (err, text) = call(&c, "play", json!({"sound": "Lead", "before": true})).await;
    assert!(!err, "{text}");
    let (err, text) = call(&c, "export", json!({"sound": "Kick"})).await;
    assert!(
        !err && dir.join("exports/Mine - Kick.wav").exists(),
        "{text}"
    );

    // Everything survives closing and reopening.
    let again = connect(session(dir.clone())).await;
    let (_, text) = call(&again, "get_project", json!({})).await;
    assert!(text.contains("\"Mine\"") && text.contains("Lead"), "{text}");
    let (err, _) = call(&again, "undo", json!({})).await;
    assert!(!err);
}

#[tokio::test]
async fn vague_wrong_and_impossible_requests_are_explained() {
    let c = connect(session(folder("errors"))).await;
    let rev = revision(&c).await;
    for (tool, args, hint) in [
        ("get_sound", json!({"sound": "kik"}), "Sounds here"),
        (
            "get_sound",
            json!({"sound": "cym"}),
            "Did you mean 'Cymbal'",
        ),
        (
            "shape_sound",
            json!({"sound": "Kick", "said": "s", "words": [{"word": "sparklier"}], "revision": rev}),
            "set_controls",
        ),
        (
            "shape_sound",
            json!({"sound": "Kick", "said": "s", "words": [], "revision": rev}),
            "at least one",
        ),
        (
            "set_controls",
            json!({"sound": "Kick", "said": "s", "revision": rev,
            "ops": [{"op": "shape", "attack": 0, "decay": 9999, "sustain": 1, "release": 0}]}),
            "between",
        ),
        (
            "set_controls",
            json!({"sound": "Kick", "said": "s", "revision": rev, "beats": 1000}),
            "64 beats",
        ),
        (
            "delete_sound",
            json!({"sound": "Sine", "revision": rev}),
            "delete those first",
        ),
        ("open_project", json!({"name": "../../evil"}), "letters"),
        (
            "create_sound",
            json!({"name": "Kick", "said": "s"}),
            "already",
        ),
        ("nonsense", json!({}), "no tool"),
    ] {
        let (err, text) = call(&c, tool, args).await;
        assert!(err && text.contains(hint), "{tool}: {text}");
    }
    assert_eq!(
        revision(&c).await,
        rev,
        "a refused request must change nothing"
    );
}

#[tokio::test]
async fn connector_opens_the_app_only_when_a_tool_is_used() {
    let dir = folder("link");
    let file = dir.join("link.json");
    let shared = session(dir.clone());
    let launches = Arc::new(AtomicUsize::new(0));
    let (ready, start) = tokio::sync::oneshot::channel::<()>();
    let serve_file = file.clone();
    tokio::spawn(async move {
        start.await.unwrap();
        studio::link::serve(shared, &serve_file).await.unwrap();
    });
    let ready = Mutex::new(Some(ready));
    let count = launches.clone();
    let proxy = Proxy::new(file.clone(), move || {
        count.fetch_add(1, Ordering::SeqCst);
        if let Some(ready) = ready.lock().unwrap().take() {
            ready.send(()).unwrap();
        }
        Ok(())
    });
    let (client, server) = tokio::io::duplex(1 << 20);
    tokio::spawn(async move {
        let s = proxy.serve(server).await.unwrap();
        let _ = s.waiting().await;
    });
    let c = ().serve(client).await.unwrap();

    // Claude connecting and reading the tool list must not open anything.
    assert!(c.list_all_tools().await.unwrap().len() >= 19);
    assert_eq!(launches.load(Ordering::SeqCst), 0);
    for _ in 0..2 {
        let (err, text) = call(&c, "get_project", json!({})).await;
        assert!(!err && text.contains("Sine"), "{text}");
    }
    assert_eq!(launches.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn the_app_refuses_connections_without_the_secret() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let dir = folder("secret");
    let file = dir.join("link.json");
    let shared = session(dir.clone());
    let serve_file = file.clone();
    tokio::spawn(async move { studio::link::serve(shared, &serve_file).await });
    while !file.exists() {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let address: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let port = address["port"].as_u64().unwrap() as u16;
    let mut intruder = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    intruder.write_all(&[b'0'; 65]).await.unwrap();
    intruder
        .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n")
        .await
        .ok();
    let mut got = Vec::new();
    let _ = intruder.read_to_end(&mut got).await;
    assert!(got.is_empty(), "answered without the secret");
}
