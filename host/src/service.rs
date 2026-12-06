//! The service ties the engine to the world: a minute tick, the browser bridge, storage and the UI.
use crate::db::Db;
use crate::win;
use bobbin_core::*;
use chrono::{Datelike, Local, Timelike};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

/// The window side: the Tauri shell implements this.
pub trait Ui: Send + Sync {
    /// Send an event to the main window.
    fn emit(&self, event: &str, payload: Value);
    /// Show a nudge or claim in Bobbin's own always-on-top card (outside the browser).
    fn show_card(&self, payload: Value);
    fn hide_card(&self);
    /// Bring the main window forward (new day, onboarding).
    fn show_main(&self);
    /// Cover the screen with the 5-second breath. False when there's no screen for it (tests); the switch then happens at once.
    fn show_breath(&self, _title: &str) -> bool {
        false
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub onboarded: bool,
    /// Nudges stay off until this minute (the quiet learning days).
    pub quiet_until: i64,
    pub paused_until: i64,
    pub areas: Vec<String>,
    pub subs: Vec<String>,
    pub apps: Vec<String>,
    /// Short names for areas in the level card ("Combinatorics" -> "Combi").
    pub shorts: std::collections::HashMap<String, String>,
    /// The planning day the person ended early with "End the day".
    pub ended_day: String,
    /// Off: no 5-second breath between choosing a material and switching to it.
    pub skip_breath: bool,
    /// On: Switch only minimises what distracted you. Off (default): it closes the tab or app.
    pub keep_drift: bool,
}

#[derive(Default)]
pub struct Hub {
    pub browser: Activity,
    pub browser_at: i64,
    pub window: win::Foreground,
    pub signals: Vec<Signal>,
    /// The nudge or claim currently shown, and where.
    pub card_in_browser: bool,
    /// A nudge sent to the browser and not yet confirmed on screen: (id, when).
    pub awaiting: Option<(String, std::time::Instant)>,
    /// The window that was in front when Bobbin's own card showed a nudge; minimised on Switch.
    pub drift_win: isize,
    pub drift_at: Option<std::time::Instant>,
    /// A switch waiting for the breath to end: the material and the window to minimise.
    pub pending_switch: Option<(Resource, isize)>,
}

pub struct Service {
    pub engine: Mutex<Engine>,
    pub db: Mutex<Db>,
    pub hub: Mutex<Hub>,
    pub settings: Mutex<Settings>,
    pub token: String,
    pub ext_tx: broadcast::Sender<String>,
    pub ext_clients: AtomicUsize,
    /// Seconds between ticks; set by the runner (15 s in the app).
    pub tick_s: std::sync::atomic::AtomicU32,
    pub ui: Arc<dyn Ui>,
    pub apps: Mutex<Vec<(String, String)>>,
    rel: WordOverlap,
}

pub fn now_min() -> i64 {
    chrono::Utc::now().timestamp() / 60
}

fn tod() -> u32 {
    let n = Local::now();
    n.hour() * 60 + n.minute()
}

/// The planning day turns over at 4am, so a late night still counts as "today".
pub fn day_key() -> String {
    let n = Local::now() - chrono::Duration::hours(4);
    format!("{:04}-{:02}-{:02}", n.year(), n.month(), n.day())
}

pub fn rand_token() -> String {
    let t = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0) as u64;
    let mut x = t ^ 0x9E37_79B9_7F4A_7C15 ^ (std::process::id() as u64) << 17;
    let mut s = String::new();
    const A: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    for _ in 0..8 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.push(A[(x % A.len() as u64) as usize] as char);
    }
    s
}

impl Service {
    pub fn new(db_path: &Path, ui: Arc<dyn Ui>) -> Arc<Self> {
        let db = Db::open(db_path).unwrap_or_else(|_| Db::memory());
        let token = db.get("token").unwrap_or_else(|| {
            let t = rand_token();
            db.set("token", &t);
            t
        });
        let settings: Settings = db.get("settings").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let mut engine: Engine = db.get("engine").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| Engine::new(&day_key(), now_min() as u64));
        engine.repair();
        // Learn bedtime from the last time Bobbin was running at night.
        if let Some(hb) = db.get("heartbeat").and_then(|s| s.parse::<i64>().ok()) {
            let gap = now_min() - hb;
            if gap > 180 {
                let off = Local::now().offset().local_minus_utc() as i64 / 60;
                let t = ((hb + off) % 1440 + 1440) % 1440;
                if t >= 21 * 60 || t < 5 * 60 {
                    let v = if t < 12 * 60 { t + 1440 } else { t } as u32;
                    engine.profile.nights.push(v);
                    if engine.profile.nights.len() > 30 {
                        engine.profile.nights.remove(0);
                    }
                }
            }
        }
        let (ext_tx, _) = broadcast::channel(64);
        let apps = win::start_menu_apps();
        Arc::new(Service {
            engine: Mutex::new(engine),
            db: Mutex::new(db),
            hub: Mutex::new(Hub::default()),
            settings: Mutex::new(settings),
            token,
            ext_tx,
            ext_clients: AtomicUsize::new(0),
            tick_s: std::sync::atomic::AtomicU32::new(60),
            ui,
            apps: Mutex::new(apps),
            rel: WordOverlap,
        })
    }

    pub fn ext_connected(&self) -> bool {
        self.ext_clients.load(Ordering::Relaxed) > 0
    }

    pub fn to_ext(&self, v: Value) {
        let _ = self.ext_tx.send(v.to_string());
    }

    fn save(&self) {
        let db = self.db.lock().unwrap();
        if let Ok(s) = serde_json::to_string(&*self.engine.lock().unwrap()) {
            db.set("engine", &s);
        }
        if let Ok(s) = serde_json::to_string(&*self.settings.lock().unwrap()) {
            db.set("settings", &s);
        }
    }

    pub fn push_state(&self) {
        self.ui.emit("state", self.snapshot());
    }

    /// Everything the main window draws.
    pub fn snapshot(&self) -> Value {
        let e = self.engine.lock().unwrap();
        let s = self.settings.lock().unwrap();
        let now = now_min();
        let best = e.profile.bandit.iter().max_by(|a, b| {
            let fa = a.1[0] as f32 / (a.1[0] + a.1[1]) as f32;
            let fb = b.1[0] as f32 / (b.1[0] + b.1[1]) as f32;
            fa.partial_cmp(&fb).unwrap()
        }).map(|x| x.0.clone()).unwrap_or_default();
        let screen = if !s.onboarded {
            "onboarding"
        } else if s.ended_day == e.day {
            "evening"
        } else if e.plan_start.is_none() && !e.free_day {
            "morning"
        } else {
            "day"
        };
        let off = Local::now().offset().local_minus_utc() as i64 / 60;
        json!({
            "now": now,
            "offset": off,
            "tod": tod(),
            "day": e.day,
            "screen": screen,
            "tasks": e.tasks,
            "current": e.current,
            "plan_start": e.plan_start,
            "free_day": e.free_day,
            "energy": e.energy,
            "stats": e.stats,
            "segments": e.segments,
            "quiet": e.quiet,
            "last": e.last,
            "profile": {
                "attention": e.profile.attention,
                "max_drift": e.profile.max_drift_s,
                "max_drift_said": e.profile.max_drift_said,
                "zone_idle": e.profile.zone_idle,
                "sleep": e.profile.sleep_estimate(),
                "wake": e.profile.wake_said,
                "best_nudge": best,
                "nights": e.profile.nights.len(),
            },
            "sparks": e.sparks.iter().rev().take(5).collect::<Vec<_>>(),
            "unsorted": e.unsorted(),
            "browser": self.ext_connected(),
            "token": self.token,
            "quiet_days": s.quiet_until > now,
            "quiet_until": s.quiet_until,
            "paused": s.paused_until > now,
            "settings": *s,
        })
    }

    // ---------- The minute tick ----------

    pub fn tick(&self) {
        let now = now_min();
        let day = day_key();
        {
            let mut e = self.engine.lock().unwrap();
            // ISO dates compare as strings; a day planned ahead (from the evening screen) isn't rolled back.
            if e.day.as_str() < day.as_str() && self.settings.lock().unwrap().onboarded {
                e.new_day(&day);
                drop(e);
                self.ui.show_main();
            }
        }
        let idle = win::idle_seconds();
        let scrolls = win::take_scrolls();
        let (activity, mut signals) = {
            let mut h = self.hub.lock().unwrap();
            let fresh = now - h.browser_at <= 2;
            let fg = if cfg!(windows) { win::foreground() } else { h.window.clone() };
            h.window = fg.clone();
            let browser_front = fg.exe.is_empty() || win::is_browser(&fg.exe);
            // The extension only knows the tab it last saw. If the window title disagrees (another
            // browser, a profile or window without the extension), trust the window title.
            let agrees = || {
                let t = h.browser.title.trim();
                let w = fg.title.trim();
                fg.exe.is_empty() || t.is_empty() || w.is_empty() || w.starts_with(t) || t.starts_with(strip_browser(w))
            };
            let mut a = if browser_front && fresh && agrees() {
                h.browser.clone()
            } else if browser_front && !fg.exe.is_empty() && !strip_browser(&fg.title).is_empty() {
                Activity { source: "window".into(), exe: fg.exe.clone(), title: strip_browser(&fg.title).to_string(), ..Default::default() }
            } else if !fg.exe.is_empty() {
                Activity { source: "window".into(), exe: fg.exe.clone(), title: fg.title.clone(), ..Default::default() }
            } else {
                Activity::default()
            };
            // A playing video in a background tab still counts, as "away".
            if !browser_front && fresh && h.browser.video.as_ref().map_or(false, |v| v.playing) {
                a = Activity { away: true, ..h.browser.clone() };
            }
            a.idle_s = idle;
            if idle > 600 && !a.video.as_ref().map_or(false, |v| v.playing) {
                a = Activity { idle_s: idle, ..Default::default() };
            }
            (a, std::mem::take(&mut h.signals))
        };
        if scrolls > 30 && activity.source == "window" {
            signals.push(Signal::NaturalBreak);
        }
        let (quiet_days, paused) = {
            let s = self.settings.lock().unwrap();
            (s.quiet_until > now, s.paused_until > now)
        };
        let ended = { let s = self.settings.lock().unwrap(); s.ended_day == self.engine.lock().unwrap().day };
        if ended {
            self.db.lock().unwrap().set("heartbeat", &now.to_string());
            return;
        }
        let actions = {
            let mut e = self.engine.lock().unwrap();
            e.tick_s = self.tick_s.load(Ordering::Relaxed);
            let acts = e.tick(now, tod(), &activity, &signals, &self.rel);
            let v = e.last.as_ref().map(|c| format!("{:?}", c.verdict)).unwrap_or_default();
            let task = e.current.clone().unwrap_or_default();
            self.db.lock().unwrap().event(now, &activity.source, &activity.url, &activity.title, &activity.exe, &v, &task);
            if (quiet_days || paused) && e.open_nudge.is_some() {
                e.open_nudge = None;
            }
            acts
        };
        for a in actions {
            self.act(a, quiet_days || paused, &activity);
        }
        self.db.lock().unwrap().set("heartbeat", &now.to_string());
        self.save();
        self.push_state();
    }

    fn act(&self, a: Action, silent: bool, activity: &Activity) {
        let in_browser = activity.source == "browser" && self.ext_connected();
        match a {
            Action::Quiet { mode } => self.to_ext(json!({ "type": "quiet", "mode": mode })),
            Action::Preload { resource, .. } => {
                if matches!(resource, Resource::Video { .. } | Resource::Web { .. }) && self.ext_connected() {
                    self.to_ext(json!({ "type": "open", "resource": resource, "background": true }));
                }
            }
            Action::DropPreload => self.to_ext(json!({ "type": "drop_preload" })),
            Action::Nudge(n) if !silent => {
                let mut h = self.hub.lock().unwrap();
                h.card_in_browser = in_browser;
                h.awaiting = if in_browser { Some((n.id.clone(), std::time::Instant::now())) } else { None };
                drop(h);
                self.note_drift_window();
                if in_browser {
                    self.to_ext(self.nudge_msg(&n));
                } else {
                    self.ui.show_card(self.nudge_msg(&n));
                }
            }
            Action::Ask { task, item, title } if !silent => {
                let tt = self.engine.lock().unwrap().task(&task).map(|t| t.title.clone()).unwrap_or_default();
                self.to_ext(json!({ "type": "ask", "task": task, "item": item, "title": title, "taskTitle": tt, "breathe": self.breathe(), "count": self.material_count(&task) }));
            }
            Action::Claim { task, title, detail } => {
                let msg = json!({ "type": "claim", "task": task, "title": title, "detail": detail });
                self.ui.emit("claim", msg.clone());
                if in_browser {
                    self.to_ext(msg);
                } else {
                    self.ui.show_card(msg);
                }
            }
            _ => {}
        }
    }

    // ---------- From the browser ----------

    pub fn from_ext(&self, m: &Value) {
        let now = now_min();
        match m["type"].as_str().unwrap_or("") {
            "activity" => {
                if let Ok(a) = serde_json::from_value::<Activity>(m.clone()) {
                    let mut h = self.hub.lock().unwrap();
                    h.browser = a;
                    h.browser_at = now;
                }
            }
            // From Chrome's tab list: always current, even for pages without Bobbin's script.
            "tab" => {
                let url = m["url"].as_str().unwrap_or("").to_string();
                let title = m["title"].as_str().unwrap_or("").to_string();
                let mut h = self.hub.lock().unwrap();
                if h.browser.url != url {
                    h.browser = Activity { source: "browser".into(), url, title, ..Default::default() };
                } else {
                    h.browser.title = title;
                }
                h.browser_at = now;
            }
            "signal" => {
                if let Ok(s) = serde_json::from_value::<Signal>(m["signal"].clone()) {
                    self.hub.lock().unwrap().signals.push(s);
                }
            }
            "nudge_response" => {
                let choice = if m["choice"] == "primary" { Choice::Primary } else { Choice::Secondary };
                self.respond(m["id"].as_str().unwrap_or(""), choice, m["text"].as_str().map(String::from));
            }
            "ask_answer" => {
                let o = self.engine.lock().unwrap().answer_ask(m["task"].as_str().unwrap_or(""), m["item"].as_str().unwrap_or(""), m["yes"].as_bool().unwrap_or(false), now);
                if o.close_tab {
                    // "No, switch": close the drift tab, then land on the material (asking which only when needed).
                    // The ask bar closes its own tab when closing is on; nothing else of the person's gets touched.
                    self.hub.lock().unwrap().drift_win = 0;
                    if self.close_drift() {
                        self.to_ext(json!({ "type": "switch_back", "resource": Value::Null }));
                    }
                    self.switch_to(m["task"].as_str().unwrap_or(""));
                    self.db.lock().unwrap().nudge(now, "ask", "AskNo", "primary", m["task"].as_str().unwrap_or(""));
                }
                if o.drop_preload {
                    self.to_ext(json!({ "type": "drop_preload" }));
                }
                self.save();
                self.push_state();
            }
            "shown" => {
                let mut h = self.hub.lock().unwrap();
                if h.awaiting.as_ref().map_or(false, |(id, _)| m["id"].as_str() == Some(id.as_str())) {
                    h.awaiting = None;
                }
            }
            "claim_response" => {
                if m["claim"].as_bool().unwrap_or(false) {
                    self.set_done(m["task"].as_str().unwrap_or(""), true);
                }
            }
            "undeliverable" | "nudge_tab_closed" => {
                self.hub.lock().unwrap().awaiting = None;
                // The browser couldn't show it (a chrome:// page, for example): use Bobbin's own card.
                let open = self.engine.lock().unwrap().open_nudge.clone();
                if let Some(n) = open {
                    self.note_drift_window();
                    self.ui.show_card(self.nudge_msg(&n));
                }
            }
            _ => {}
        }
    }

    // ---------- Commands from the windows ----------

    pub fn respond(&self, id: &str, choice: Choice, text: Option<String>) -> Value {
        let now = now_min();
        let (o, kind, task) = {
            let mut e = self.engine.lock().unwrap();
            let n = e.open_nudge.clone();
            let o = e.respond(id, choice, text, now);
            (o, n.as_ref().map(|n| format!("{:?}", n.kind)).unwrap_or_default(), n.and_then(|n| n.task).unwrap_or_default())
        };
        self.db.lock().unwrap().nudge(now, id, &kind, if choice == Choice::Primary { "primary" } else { "secondary" }, &task);
        if o.drop_preload {
            self.to_ext(json!({ "type": "drop_preload" }));
        }
        win::allow_foreground();
        let asking = match &o.open {
            Some(_) => self.switch_to(o.task.as_deref().unwrap_or(&task)),
            None => false,
        };
        if o.rewind > 0 {
            self.to_ext(json!({ "type": "rewind", "secs": o.rewind }));
        }
        if o.pause {
            self.to_ext(json!({ "type": "pause" }));
        }
        if !asking {
            self.ui.hide_card();
        }
        self.to_ext(json!({ "type": "close" }));
        self.save();
        self.push_state();
        json!({ "xp": o.xp, "materials": asking })
    }

    fn material_count(&self, task: &str) -> usize {
        self.engine.lock().unwrap().task(task).map_or(0, |t| t.resources.len())
    }

    /// A nudge as the card and the extension get it: with the breathing choice and how many materials wait.
    fn nudge_msg(&self, n: &Nudge) -> Value {
        let count = n.task.as_deref().map_or(0, |t| self.material_count(t));
        json!({ "type": "nudge", "nudge": n, "breathe": self.breathe(), "count": count })
    }

    pub fn breathe(&self) -> bool {
        !self.settings.lock().unwrap().skip_breath
    }

    fn note_drift_window(&self) {
        let h = win::foreground_hwnd();
        let mut hub = self.hub.lock().unwrap();
        hub.drift_win = h;
        hub.drift_at = Some(std::time::Instant::now());
    }

    /// The window the person drifted into, if it was noted in the last 10 minutes (an old one is never touched).
    fn take_drift(&self) -> isize {
        let mut hub = self.hub.lock().unwrap();
        let h = std::mem::take(&mut hub.drift_win);
        match hub.drift_at.take() {
            Some(at) if at.elapsed().as_secs() < 600 => h,
            _ => 0,
        }
    }

    fn close_drift(&self) -> bool {
        !self.settings.lock().unwrap().keep_drift
    }

    /// Minimise the window the user drifted into. Browsers stay (their tab is handled by the extension), and so does Bobbin.
    fn leave_drift(&self) {
        // Keep the window noted: once a material is picked, Switch may still close it.
        let h = self.hub.lock().unwrap().drift_win;
        let exe = win::exe_of(h);
        if h != 0 && !exe.is_empty() && !win::is_browser(&exe) && !exe.eq_ignore_ascii_case("bobbin.exe") {
            win::minimize(h);
        }
    }

    /// Open a resume point and make sure it ends up in front, even when the user was in another program.
    /// With breathing on, a full-screen breath comes first and the switch happens when it ends.
    fn come_forward(&self, r: &Resource) {
        let h = self.take_drift();
        win::allow_foreground();
        if self.breathe() {
            self.hub.lock().unwrap().pending_switch = Some((r.clone(), h));
            if self.ui.show_breath(r.title()) {
                return;
            }
            self.hub.lock().unwrap().pending_switch = None;
        }
        self.do_switch(r, h);
    }

    /// The breath ended (or was skipped): switch now, while it still covers the screen.
    pub fn finish_switch(&self) {
        let p = self.hub.lock().unwrap().pending_switch.take();
        if let Some((r, h)) = p {
            self.do_switch(&r, h);
        }
    }

    fn do_switch(&self, r: &Resource, h: isize) {
        win::allow_foreground();
        let close = self.close_drift();
        let exe = win::exe_of(h);
        // Close the distracting tab first, so it can't be mistaken for the one to land on.
        if close && h != 0 && win::is_browser(&exe) {
            self.to_ext(json!({ "type": "close_drift", "resource": r }));
        }
        self.open(r);
        let in_browser = match r {
            Resource::Video { .. } | Resource::Web { .. } => true,
            Resource::Pdf { path, .. } => path.starts_with("http"),
            _ => false,
        };
        std::thread::spawn(move || {
            // Give the browser a moment to open the tab, then clear the way and bring it forward.
            std::thread::sleep(std::time::Duration::from_millis(300));
            if h != 0 && !exe.is_empty() && !win::is_browser(&exe) && !exe.eq_ignore_ascii_case("bobbin.exe") {
                if close { win::close_window(h) } else { win::minimize(h) }
            }
            if in_browser {
                std::thread::sleep(std::time::Duration::from_millis(150));
                win::focus_browser();
            }
        });
    }

    /// Switch to a task's material. If the person was in one when they drifted, go straight back to it.
    /// Otherwise, with more than one, ask which first; returns true when asking.
    fn switch_to(&self, task: &str) -> bool {
        let found = {
            let e = self.engine.lock().unwrap();
            e.task(task).map(|t| (t.title.clone(), t.resources.clone(), e.was_using(task)))
        };
        let Some((title, rs, using)) = found else { return false };
        if rs.is_empty() {
            self.ui.show_main();
            return false;
        }
        if let Some(i) = using {
            let r = self.engine.lock().unwrap().pick_resource(task, i);
            if i != 0 {
                self.to_ext(json!({ "type": "drop_preload" }));
            }
            if let Some(r) = r {
                self.come_forward(&r);
            }
            return false;
        }
        if rs.len() > 1 {
            self.leave_drift();
            let items: Vec<Value> = rs.iter().map(material_json).collect();
            self.ui.show_card(json!({ "type": "materials", "task": task, "title": title, "items": items }));
            return true;
        }
        self.come_forward(&rs[0]);
        false
    }

    /// The user picked material `i` of a task from the "which one" card.
    pub fn pick_material(&self, task: &str, i: usize) {
        let r = self.engine.lock().unwrap().pick_resource(task, i);
        if let Some(r) = r {
            // The first one was opened in the background ahead of time; any other choice makes it unneeded.
            if i != 0 {
                self.to_ext(json!({ "type": "drop_preload" }));
            }
            self.come_forward(&r);
        }
        self.ui.hide_card();
        self.save();
        self.push_state();
    }

    pub fn remove_material(&self, task: &str, i: usize) {
        self.engine.lock().unwrap().remove_resource(task, i);
        self.save();
        self.push_state();
    }

    pub fn open(&self, r: &Resource) {
        match r {
            Resource::Video { .. } | Resource::Web { .. } => {
                if self.ext_connected() {
                    self.to_ext(json!({ "type": "open", "resource": r, "background": false }));
                } else {
                    let url = match r {
                        Resource::Video { url, pos, .. } if url.contains("youtube.com") || url.contains("youtu.be") => {
                            format!("{}{}t={}s", url, if url.contains('?') { "&" } else { "?" }, *pos as i64)
                        }
                        Resource::Video { url, .. } | Resource::Web { url, .. } => url.clone(),
                        _ => unreachable!(),
                    };
                    win::shell_open(&url, &[]);
                }
            }
            Resource::Pdf { path, page, .. } => {
                if path.starts_with("http") {
                    win::shell_open(&format!("{}#page={}", path.split('#').next().unwrap_or(path), page), &[]);
                } else {
                    win::open_pdf(path, *page);
                }
            }
            Resource::App { exe, arg, .. } => {
                let args: Vec<String> = if arg.is_empty() { vec![] } else { vec![arg.clone()] };
                win::shell_open(exe, &args);
            }
        }
    }

    pub fn add_task(&self, title: &str, kind: Kind, mins: u32, area: &str) -> Value {
        let t = Task {
            id: String::new(),
            title: title.into(),
            area: area.into(),
            kind,
            mins,
            main: false,
            done: false,
            resources: vec![],
            tags: vec![],
            claimed_at: None,
            start: None,
            on_plan_min: 0,
        };
        self.engine.lock().unwrap().add_task(t);
        self.save();
        self.push_state();
        self.snapshot()
    }

    pub fn remove_task(&self, id: &str) {
        self.engine.lock().unwrap().remove_task(id);
        self.save();
        self.push_state();
    }

    pub fn set_done(&self, id: &str, done: bool) -> u32 {
        let xp = self.engine.lock().unwrap().set_done(id, done, now_min());
        self.save();
        self.push_state();
        xp
    }

    pub fn set_main(&self, id: &str) {
        let mut e = self.engine.lock().unwrap();
        for t in e.tasks.iter_mut() {
            t.main = t.id == id;
        }
        e.layout();
        drop(e);
        self.save();
        self.push_state();
    }

    pub fn set_mins(&self, id: &str, mins: u32) {
        let mut e = self.engine.lock().unwrap();
        if let Some(t) = e.tasks.iter_mut().find(|t| t.id == id) {
            t.mins = mins;
        }
        e.layout();
        drop(e);
        self.save();
        self.push_state();
    }

    pub fn start_task(&self, id: &str) {
        let r = self.engine.lock().unwrap().start_task(id, now_min());
        if let Some(r) = r {
            self.open(&r);
        }
        self.save();
        self.push_state();
    }

    pub fn attach(&self, id: &str, r: Resource) {
        self.engine.lock().unwrap().attach(id, r);
        self.save();
        self.push_state();
    }

    pub fn set_energy(&self, e: &str) {
        self.engine.lock().unwrap().energy = e.into();
        self.save();
    }

    pub fn free_day(&self) {
        let mut e = self.engine.lock().unwrap();
        e.free_day = true;
        e.plan_start = Some(now_min());
        drop(e);
        self.save();
        self.push_state();
    }

    pub fn same_as_yesterday(&self) {
        // Carry-overs are already in the list; nothing else is kept from yesterday's plan in v1.
        self.push_state();
    }

    pub fn sort(&self, item: &str, useful: bool) {
        self.engine.lock().unwrap().sort(item, useful);
        self.save();
        self.push_state();
    }

    pub fn new_day(&self) {
        // Ended today already: "Set up tomorrow" plans the next day.
        let ended = self.settings.lock().unwrap().ended_day == day_key();
        let day = if ended { (Local::now() - chrono::Duration::hours(4) + chrono::Duration::days(1)).format("%Y-%m-%d").to_string() } else { day_key() };
        self.engine.lock().unwrap().new_day(&day);
        self.save();
        self.push_state();
    }

    pub fn pause(&self, minutes: i64) {
        self.settings.lock().unwrap().paused_until = now_min() + minutes;
        self.save();
        self.push_state();
    }

    /// Settings the person can change any time: focus span (min), max drift (s), sleep and wake, area short names.
    pub fn configure(&self, v: &Value) {
        {
            let mut e = self.engine.lock().unwrap();
            if let Some(x) = v["attention"].as_f64() {
                e.profile.attention = (x as f32).clamp(5.0, 120.0);
            }
            if let Some(x) = v["max_drift"].as_u64() {
                let x = (x as u32).clamp(30, 900);
                e.profile.max_drift_s = x;
                e.profile.max_drift_said = x;
            }
            if let Some(x) = v["sleep"].as_u64() {
                e.profile.sleep_said = x as u32 % 1440;
            }
            if let Some(x) = v["wake"].as_u64() {
                e.profile.wake_said = x as u32 % 1440;
            }
        }
        if let Some(b) = v["breathe"].as_bool() {
            self.settings.lock().unwrap().skip_breath = !b;
        }
        if let Some(b) = v["close_drift"].as_bool() {
            self.settings.lock().unwrap().keep_drift = !b;
        }
        if let Some(m) = v["shorts"].as_object() {
            let mut s = self.settings.lock().unwrap();
            for (k, val) in m {
                match val.as_str().map(str::trim) {
                    Some(t) if !t.is_empty() => { s.shorts.insert(k.clone(), t.chars().take(10).collect()); }
                    _ => { s.shorts.remove(k); }
                }
            }
        }
        self.save();
        self.push_state();
    }

    /// "End the day": tracking stops until the next planning day.
    pub fn end_day(&self) {
        let day = self.engine.lock().unwrap().day.clone();
        self.settings.lock().unwrap().ended_day = day;
        self.ui.hide_card();
        self.to_ext(json!({ "type": "close" }));
        self.to_ext(json!({ "type": "quiet", "mode": "off" }));
        self.save();
        self.push_state();
    }

    /// A video or page picked in the search window, attached to a task.
    pub fn pick(&self, task: &str, url: &str, title: &str) {
        self.attach(task, link_resource(url, title));
        self.db.lock().unwrap().event(now_min(), "pick", url, title, "", "", task);
    }

    pub fn onboard(&self, areas: Vec<String>, subs: Vec<String>, apps: Vec<String>, sleep: u32, wake: u32, skip_quiet: bool) {
        {
            let mut s = self.settings.lock().unwrap();
            s.onboarded = true;
            s.areas = areas;
            s.subs = subs;
            s.apps = apps;
            s.quiet_until = if skip_quiet { 0 } else { now_min() + 2 * 1440 };
        }
        {
            let mut e = self.engine.lock().unwrap();
            e.profile.sleep_said = sleep;
            e.profile.wake_said = wake;
        }
        self.save();
        self.push_state();
    }

    /// A nudge sent to the browser that the page never confirmed within 5 s goes to Bobbin's own card.
    pub fn check_receipts(&self) {
        let late = {
            let mut h = self.hub.lock().unwrap();
            match &h.awaiting {
                Some((id, at)) if at.elapsed().as_secs() >= 5 => { let id = id.clone(); h.awaiting = None; Some(id) }
                _ => None,
            }
        };
        if let Some(id) = late {
            let n = self.engine.lock().unwrap().open_nudge.clone().filter(|n| n.id == id);
            if let Some(n) = n {
                self.note_drift_window();
                self.ui.show_card(self.nudge_msg(&n));
            }
        }
    }

    pub fn end_quiet_days(&self) {
        self.settings.lock().unwrap().quiet_until = 0;
        self.save();
        self.push_state();
    }

    /// The search bar: apps, recent pages, a pasted link and the clipboard.
    /// Apps to attach: the default PDF reader, then the apps you use most, then well-known work apps, then the rest.
    pub fn app_list(&self, q: &str) -> Value {
        let low = q.trim().to_lowercase();
        let hit = |n: &str| low.is_empty() || n.to_lowercase().contains(&low);
        let mut out = vec![];
        let row = |group: &str, kind: &str, name: &str, detail: &str, exe: &str| json!({ "group": group, "kind": kind, "name": name, "detail": detail, "resource": Resource::App { exe: exe.into(), title: name.into(), arg: String::new() } });
        if let Some((name, exe)) = win::default_pdf_reader() {
            if hit(&name) || "pdf reader".contains(&low) {
                out.push(row("For PDFs", "PDF", &name, "Your default PDF reader", &exe));
            }
        }
        let mut apps: Vec<(String, String)> = self.apps.lock().unwrap().iter().filter(|(n, _)| !junk_app(n)).cloned().collect();
        apps.sort_by_key(|(n, _)| n.to_lowercase());
        apps.dedup_by_key(|(n, _)| n.to_lowercase());
        let mut used = vec![false; apps.len()];
        // Most used: what you actually keep in front, from the last month.
        let top = self.db.lock().unwrap().top_exes(now_min() - 30 * 1440, 40);
        let mut n_top = 0;
        for exe in top {
            let stem = exe.trim_end_matches(".exe").to_string();
            if win::is_browser(&exe) || ["bobbin", "explorer", "searchhost", "shellexperiencehost", "applicationframehost", "lockapp", "taskmgr", "whatsapp", "telegram", "steam", "spotify", "messenger", "discord", "epicgameslauncher", "riotclientservices", "leagueclient", "minecraft", "netflix", "instagram", "tiktok", "facebook"].contains(&stem.as_str()) {
                continue;
            }
            let want = alias(&stem);
            if let Some(i) = apps.iter().position(|(n, _)| { let l = n.to_lowercase(); l == want || l.starts_with(&want) || (want.len() >= 4 && l.contains(&want)) }) {
                if !used[i] && hit(&apps[i].0) {
                    used[i] = true;
                    out.push(row("You use most", "App", &apps[i].0, "", &apps[i].1));
                    n_top += 1;
                }
            }
            if n_top >= 6 { break; }
        }
        // Well-known study and work apps you have.
        for want in POPULAR {
            if let Some(i) = apps.iter().position(|(n, _)| n.to_lowercase().starts_with(want)) {
                if !used[i] && hit(&apps[i].0) {
                    used[i] = true;
                    out.push(row("Popular", "App", &apps[i].0, "", &apps[i].1));
                }
            }
        }
        for (i, (name, path)) in apps.iter().enumerate() {
            if !used[i] && hit(name) {
                out.push(row("All apps", "App", name, "", path));
            }
        }
        json!(out)
    }

    /// Any app picked with Windows' Open box, ready to attach.
    pub fn browse_app(&self) -> Option<Resource> {
        let p = win::browse_app()?;
        let name = p.rsplit(['\\', '/']).next().unwrap_or(&p).rsplit_once('.').map(|(a, _)| a.to_string()).unwrap_or_else(|| p.clone());
        Some(Resource::App { exe: p, title: name, arg: String::new() })
    }

    pub fn search(&self, q: &str) -> Value {
        let q = q.trim();
        let low = q.to_lowercase();
        let mut out = vec![];
        let looks_link = |s: &str| s.starts_with("http://") || s.starts_with("https://");
        if looks_link(q) {
            out.push(json!({ "kind": "Link", "name": q, "detail": "Pasted link", "resource": link_resource(q, q) }));
            return json!(out);
        }
        if q.is_empty() {
            if let Some(c) = win::clipboard_text().map(|c| c.trim().to_string()).filter(|c| looks_link(c) && c.len() < 600) {
                out.push(json!({ "kind": "Clipboard", "name": short_url(&c), "detail": c, "resource": link_resource(&c, &short_url(&c)) }));
            }
        }
        let since = now_min() - 3 * 1440;
        for (url, title) in self.db.lock().unwrap().recent_pages(since, 40) {
            if low.is_empty() || title.to_lowercase().contains(&low) || url.to_lowercase().contains(&low) {
                out.push(json!({ "kind": "Recent", "name": title, "detail": short_url(&url), "resource": link_resource(&url, &title) }));
                if out.len() >= 6 { break; }
            }
        }
        for (name, path) in self.apps.lock().unwrap().iter() {
            if !low.is_empty() && name.to_lowercase().contains(&low) {
                out.push(json!({ "kind": "App", "name": name, "detail": "Open the app", "resource": Resource::App { exe: path.clone(), title: name.clone(), arg: String::new() } }));
                if out.len() >= 12 { break; }
            }
        }
        if !low.is_empty() {
            let enc: String = q.bytes().map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
                b' ' => "+".to_string(),
                _ => format!("%{b:02X}"),
            }).collect();
            out.insert(0, json!({ "kind": "YouTube", "name": q, "detail": "Pick a video", "pick": format!("https://www.youtube.com/results?search_query={enc}") }));
            out.insert(1, json!({ "kind": "Google", "name": q, "detail": "Pick a page", "pick": format!("https://www.google.com/search?q={enc}") }));
        }
        json!(out)
    }
}

/// "Video title - YouTube - Google Chrome" -> "Video title - YouTube".
pub fn strip_browser(title: &str) -> &str {
    const SUFFIX: &[&str] = &[" - Google Chrome", " - Microsoft\u{200b} Edge", " - Microsoft Edge", " - Brave", " - Opera", " - Vivaldi", " — Mozilla Firefox", " - Mozilla Firefox", " - Arc"];
    let t = title.trim();
    for s in SUFFIX {
        if let Some(i) = t.rfind(s) {
            // Chrome adds the profile name after its own name: "… - Google Chrome - Saad".
            return t[..i].trim();
        }
    }
    t
}

fn short_url(u: &str) -> String {
    let s = u.split("://").nth(1).unwrap_or(u).trim_start_matches("www.");
    if s.chars().count() > 48 { format!("{}…", s.chars().take(47).collect::<String>()) } else { s.to_string() }
}

pub fn link_resource(url: &str, title: &str) -> Resource {
    let l = url.to_lowercase();
    if l.contains("youtube.com/watch") || l.contains("youtu.be/") || l.contains("coursera.org") || l.contains("udemy.com") || l.contains("khanacademy.org") || l.contains("10minuteschool") {
        Resource::Video { url: url.into(), title: title.into(), pos: 0.0, dur: 0.0 }
    } else if l.split(['?', '#']).next().unwrap_or("").ends_with(".pdf") {
        Resource::Pdf { path: url.into(), title: title.into(), page: 1 }
    } else {
        Resource::Web { url: url.into(), title: title.into(), anchor: String::new() }
    }
}

/// How a material shows in the "which one" card and the materials list.
pub fn material_json(r: &Resource) -> Value {
    let mmss = |s: f64| { let s = s.max(0.0) as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } };
    let (kind, sub) = match r {
        Resource::Video { url, pos, dur, .. } => ("Video", if *pos >= 5.0 { format!("At {}{}", mmss(*pos), if *dur > 0.0 { format!(" of {}", mmss(*dur)) } else { String::new() }) } else { host_of(url) }),
        Resource::Web { url, .. } => ("Page", host_of(url)),
        Resource::Pdf { page, .. } => ("PDF", format!("Page {page}")),
        Resource::App { exe, .. } => ("App", exe.rsplit(['\\', '/']).next().unwrap_or(exe).trim_end_matches(".exe").trim_end_matches(".lnk").to_string()),
    };
    json!({ "kind": kind, "title": r.title(), "sub": sub })
}

fn host_of(url: &str) -> String {
    url.split("://").nth(1).unwrap_or(url).split('/').next().unwrap_or("").trim_start_matches("www.").to_string()
}

/// Well-known work and study apps, in the order they're offered.
const POPULAR: &[&str] = &[
    "visual studio code", "word", "excel", "powerpoint", "onenote", "notion", "obsidian", "adobe acrobat", "sumatrapdf", "zotero", "anki",
    "pycharm", "intellij idea", "visual studio 20", "android studio", "jupyter", "anaconda navigator", "rstudio", "matlab", "wolfram mathematica",
    "geogebra", "desmos", "codeblocks", "dev-c++", "sublime text", "notepad++", "cursor", "figma", "photoshop", "adobe photoshop", "illustrator",
    "adobe illustrator", "premiere pro", "adobe premiere", "davinci resolve", "blender", "canva", "affinity", "zoom", "microsoft teams", "slack", "discord",
    "github desktop", "windows terminal", "powershell", "spotify",
];

/// Start-menu entries that are never study material.
fn junk_app(name: &str) -> bool {
    let l = name.to_lowercase();
    const BAD: &[&str] = &["uninstall", "readme", "read me", "help", "documentation", "manual", "release notes", "website", "on the web", "administrative tools",
        "character map", "odbc", "recovery drive", "disk cleanup", "defragment", "system information", "registry", "resource monitor", "services", "task scheduler",
        "event viewer", "component services", "computer management", "control panel", "windows tools", "bobbin", "license", "changelog", "spell checker", "support",
        "steps recorder", "iscsi", "memory diagnostic", "print management", "performance monitor", "security configuration", "remote desktop", "quick assist", "magnifier",
        "narrator", "on-screen keyboard", "windows media player legacy", "math input panel", "xps viewer", "wordpad", "check for updates", "settings"];
    BAD.iter().any(|b| l.contains(b))
}

/// What a program's exe is called in the Start menu.
fn alias(stem: &str) -> String {
    match stem {
        "code" => "visual studio code",
        "winword" => "word",
        "powerpnt" => "powerpoint",
        "onenote" => "onenote",
        "acrord32" | "acrobat" => "adobe acrobat",
        "sumatrapdf" => "sumatrapdf",
        "pycharm64" => "pycharm",
        "idea64" => "intellij idea",
        "devenv" => "visual studio 20",
        "studio64" => "android studio",
        "photoshop" => "adobe photoshop",
        "illustrator" => "adobe illustrator",
        "afterfx" => "adobe after effects",
        "adobe premiere pro" => "adobe premiere pro",
        "resolve" => "davinci resolve",
        "mathematica" => "wolfram mathematica",
        "windowsterminal" => "terminal",
        "ms-teams" => "microsoft teams",
        "notepad++" => "notepad++",
        "sublime_text" => "sublime text",
        "codeblocks" => "codeblocks",
        "devcpp" => "dev-c++",
        other => other,
    }
    .to_string()
}
