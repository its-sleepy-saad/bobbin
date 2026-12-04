//! Runs Bobbin's service without a window, printing what the UI would get. For testing the browser bridge.
use bobbin_host::{Service, Ui};
use serde_json::Value;
use std::sync::Arc;

struct Print;
impl Ui for Print {
    fn emit(&self, e: &str, p: Value) { if e != "state" { println!("EMIT {e} {p}"); } }
    fn show_card(&self, p: Value) { println!("CARD {p}"); }
    fn hide_card(&self) { println!("HIDE"); }
    fn show_main(&self) {}
}

fn main() {
    let db = std::env::temp_dir().join("bobbin-headless.db");
    let _ = std::fs::remove_file(&db);
    let svc = Service::new(&db, Arc::new(Print));
    svc.onboard(vec!["Academics".into()], vec![], vec![], 1380, 450, true);
    svc.add_task("Chem Ch 4 lecture", bobbin_core::Kind::Deep, 50, "Academics");
    let id = svc.snapshot()["tasks"][0]["id"].as_str().unwrap().to_string();
    svc.attach(&id, bobbin_core::Resource::Video { url: "https://www.youtube.com/watch?v=chem4".into(), title: "Organic Chemistry".into(), pos: 860.0, dur: 3120.0 });
    svc.start_task(&id);
    println!("TOKEN {}", svc.token);
    bobbin_host::ws::start(svc.clone());
    let every: u64 = std::env::var("TICK_MS").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    loop {
        std::thread::sleep(std::time::Duration::from_millis(if every > 0 { every } else { 60_000 }));
        if every > 0 { svc.tick(); println!("TICK {}", svc.snapshot()["last"]["verdict"]); }
    }
}
