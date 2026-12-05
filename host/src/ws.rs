//! The browser bridge: a WebSocket on 127.0.0.1 only, paired with a code shown in the app.
use crate::service::Service;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

pub const PORT: u16 = 47821;

pub async fn serve(svc: Arc<Service>) {
    let listener = match TcpListener::bind(("127.0.0.1", PORT)).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("bobbin: cannot listen on {PORT}: {e}");
            return;
        }
    };
    loop {
        let Ok((stream, _)) = listener.accept().await else { continue };
        let svc = svc.clone();
        tokio::spawn(async move {
            let Ok(ws) = tokio_tungstenite::accept_async(stream).await else { return };
            let (mut tx, mut rx) = ws.split();
            // First message must be the pairing hello.
            let hello = match tokio::time::timeout(std::time::Duration::from_secs(10), rx.next()).await {
                Ok(Some(Ok(Message::Text(t)))) => serde_json::from_str::<Value>(t.as_str()).unwrap_or(Value::Null),
                _ => return,
            };
            if hello["type"] != "hello" || hello["token"].as_str().map(|t| t.trim().to_uppercase()) != Some(svc.token.clone()) {
                let _ = tx.send(Message::text(json!({ "type": "denied" }).to_string())).await;
                return;
            }
            let quiet = svc.engine.lock().unwrap().quiet;
            if tx.send(Message::text(json!({ "type": "welcome", "quiet": quiet, "ext_version": ext_version() }).to_string())).await.is_err() {
                return;
            }
            svc.ext_clients.fetch_add(1, Ordering::Relaxed);
            svc.push_state();
            let mut out = svc.ext_tx.subscribe();
            loop {
                tokio::select! {
                    msg = rx.next() => match msg {
                        Some(Ok(Message::Text(t))) => {
                            if let Ok(v) = serde_json::from_str::<Value>(t.as_str()) {
                                if v["type"] == "ping" { continue; }
                                svc.from_ext(&v);
                            }
                        }
                        Some(Ok(Message::Ping(p))) => { let _ = tx.send(Message::Pong(p)).await; }
                        Some(Ok(_)) => {}
                        _ => break,
                    },
                    m = out.recv() => match m {
                        Ok(s) => { if tx.send(Message::text(s)).await.is_err() { break; } }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                        Err(_) => break,
                    }
                }
            }
            svc.ext_clients.fetch_sub(1, Ordering::Relaxed);
            svc.push_state();
        });
    }
}

/// Start the bridge, the Windows collectors and the minute tick on a background runtime.
pub fn start(svc: Arc<Service>) {
    let s2 = svc.clone();
    crate::win::start(Box::new(move |fg| {
        let mut h = s2.hub.lock().unwrap();
        if h.window.exe != fg.exe || h.window.title != fg.title {
            h.signals.push(bobbin_core::Signal::NaturalBreak);
        }
        h.window = fg;
    }));
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");
        rt.block_on(async move {
            tokio::spawn(serve(svc.clone()));
            // Nudges the page never confirmed go to Bobbin's own card.
            let rc = svc.clone();
            tokio::spawn(async move {
                let mut every = tokio::time::interval(std::time::Duration::from_secs(2));
                loop {
                    every.tick().await;
                    let r = rc.clone();
                    let _ = tokio::task::spawn_blocking(move || r.check_receipts()).await;
                }
            });
            // A faster clock for testing debug builds: BOBBIN_TICK_MS=1000 runs each 15-second tick every second.
            // Every 15 s, so a 1:30 drift limit is hit within a few seconds.
            svc.tick_s.store(15, std::sync::atomic::Ordering::Relaxed);
            let ms = if cfg!(debug_assertions) { std::env::var("BOBBIN_TICK_MS").ok().and_then(|s| s.parse().ok()).unwrap_or(15_000) } else { 15_000 };
            let mut every = tokio::time::interval(std::time::Duration::from_millis(ms));
            loop {
                every.tick().await;
                let s = svc.clone();
                let _ = tokio::task::spawn_blocking(move || s.tick()).await;
            }
        });
    });
}

/// The version of the extension shipped with this app, so an older loaded copy can reload itself.
fn ext_version() -> String {
    serde_json::from_str::<serde_json::Value>(include_str!("../../extension/manifest.json"))
        .ok()
        .and_then(|v| v["version"].as_str().map(String::from))
        .unwrap_or_default()
}
