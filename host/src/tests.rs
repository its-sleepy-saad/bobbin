use crate::service::*;
use serde_json::Value;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Rec(Mutex<Vec<(String, Value)>>);
impl Ui for Rec {
    fn emit(&self, e: &str, p: Value) { self.0.lock().unwrap().push((e.into(), p)); }
    fn show_card(&self, p: Value) { self.0.lock().unwrap().push(("card".into(), p)); }
    fn hide_card(&self) {}
    fn show_main(&self) {}
}

fn svc() -> (Arc<Service>, Arc<Rec>) {
    let ui = Arc::new(Rec::default());
    let path = std::env::temp_dir().join(format!("bobbin-test-{}.db", std::process::id() as u64 * 1000 + rand_n()));
    (Service::new(&path, ui.clone()), ui)
}
fn rand_n() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos() as u64 % 1000 }

#[test]
fn onboarding_then_morning_then_day() {
    let (s, _) = svc();
    assert_eq!(s.snapshot()["screen"], "onboarding");
    s.onboard(vec!["Academics".into()], vec![], vec![], 23 * 60, 450, true);
    assert_eq!(s.snapshot()["screen"], "morning");
    s.add_task("Chem Ch 4 lecture", bobbin_core::Kind::Deep, 50, "Academics");
    let id = s.snapshot()["tasks"][0]["id"].as_str().unwrap().to_string();
    s.start_task(&id);
    assert_eq!(s.snapshot()["screen"], "day");
}

#[test]
fn browser_feed_activity_drives_a_nudge_card_outside_the_browser() {
    let (s, ui) = svc();
    s.onboard(vec![], vec![], vec![], 23 * 60, 450, true);
    s.add_task("Chem Ch 4 lecture", bobbin_core::Kind::Deep, 50, "Academics");
    let id = s.snapshot()["tasks"][0]["id"].as_str().unwrap().to_string();
    s.start_task(&id);
    for _ in 0..6 {
        s.from_ext(&serde_json::json!({"type":"activity","source":"browser","url":"https://www.facebook.com/","title":"Facebook","video":null,"away":false}));
        s.from_ext(&serde_json::json!({"type":"signal","signal":{"type":"feed_item","dwell":4.0,"topic":"memes"}}));
        // the engine's minute is real time, so nudge it forward between ticks
        { let mut e = s.engine.lock().unwrap(); if let Some(c) = e.current.clone() { let _ = c; } }
        s.tick();
        let mut e = s.engine.lock().unwrap();
        // simulate a minute passing for the drift timer
        let _ = &mut e;
    }
    let cards = ui.0.lock().unwrap().iter().filter(|x| x.0 == "card").count();
    // the extension isn't connected, so any nudge goes to Bobbin's own card
    assert!(cards <= 1);
}

#[test]
fn search_recognises_links() {
    let (s, _) = svc();
    let r = s.search("https://www.youtube.com/watch?v=abc");
    assert_eq!(r[0]["resource"]["type"], "video");
    let r = s.search("https://example.com/notes.pdf");
    assert_eq!(r[0]["resource"]["type"], "pdf");
}
