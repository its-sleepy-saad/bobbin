//! The engine: one call per minute turns what is on screen into nudges, claims and day-line segments.
use crate::classify::*;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

fn max_drift_default() -> u32 {
    90
}
fn zone_idle_default() -> u32 {
    12
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    /// Longest drift allowed before Bobbin steps in, in seconds. Set at onboarding; 1:30 by default.
    #[serde(default = "max_drift_default")]
    pub max_drift_s: u32,
    /// What the person said at onboarding; learning stays within a range around it.
    #[serde(default = "max_drift_default")]
    pub max_drift_said: u32,
    /// Minutes with no pause, rewind or note before a video counts as zoned out. Learned.
    #[serde(default = "zone_idle_default")]
    pub zone_idle: u32,
    /// Learned attention span in minutes; starts at 25.
    pub attention: f32,
    /// Doomscroll score that triggers a nudge.
    pub doom_threshold: f32,
    /// Bedtime the person gave at onboarding, minute of day.
    pub sleep_said: u32,
    pub wake_said: u32,
    /// Last PC close at night, minute of day (after midnight counted past 1440).
    pub nights: Vec<u32>,
    /// Thompson-sampling counts per nudge type: [successes + 1, failures + 1].
    pub bandit: HashMap<String, [u32; 2]>,
    /// Apps attached to a task stay with it: the next time a task with that name is added, they come along.
    #[serde(default)]
    pub task_apps: HashMap<String, Vec<Resource>>,
}

impl Default for Profile {
    fn default() -> Self {
        let mut bandit = HashMap::new();
        for k in ["go_deeper", "reflect", "recall", "body_break"] {
            bandit.insert(k.to_string(), [1, 1]);
        }
        bandit.insert("reflect".into(), [2, 1]);
        Profile { max_drift_s: 90, max_drift_said: 90, zone_idle: 12, attention: 25.0, doom_threshold: 0.6, sleep_said: 23 * 60, wake_said: 7 * 60 + 30, nights: vec![], bandit, task_apps: HashMap::new() }
    }
}

impl Profile {
    /// Blend the stated bedtime with real last-close times; real data gains weight night by night.
    pub fn sleep_estimate(&self) -> u32 {
        let said = if self.sleep_said < 12 * 60 { self.sleep_said + 1440 } else { self.sleep_said } as f32;
        if self.nights.is_empty() {
            return said as u32 % 1440;
        }
        let recent: Vec<u32> = self.nights.iter().rev().take(14).copied().collect();
        let avg = recent.iter().sum::<u32>() as f32 / recent.len() as f32;
        let w = (recent.len() as f32 * 0.2).min(0.85);
        ((said * (1.0 - w) + avg * w) as u32) % 1440
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Stats {
    pub on_plan_min: u32,
    pub drift_min: u32,
    pub switches: u32,
    pub came_back: Vec<Minute>,
    pub xp: u32,
    pub level: u32,
    pub area_xp: HashMap<String, u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
struct Drift {
    secs: u32,
    /// Seconds spent waiting for a natural break after the limit.
    pending: u32,
    preloaded: bool,
    threshold: u32,
    /// When Bobbin asked "Is this for X?" about unclear content, in drift seconds.
    asked_at: Option<u32>,
    /// Seconds spent back on plan or somewhere neutral since the last drift. Only a real return clears the timer.
    calm: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
struct Attention {
    study: u32,
    last_engaged: Minute,
    zoned: bool,
    offered_break: bool,
    /// When the video tab went to the background while still playing.
    away_since: Option<Minute>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct FeedItem {
    pub t: Minute,
    pub dwell: f64,
    pub topic: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Engine {
    pub day: String,
    pub tasks: Vec<Task>,
    pub current: Option<String>,
    pub plan_start: Option<Minute>,
    pub free_day: bool,
    pub energy: String,
    pub profile: Profile,
    pub stats: Stats,
    pub segments: Vec<Segment>,
    pub sparks: Vec<(Minute, String)>,
    pub open_nudge: Option<Nudge>,
    pub last: Option<Classified>,
    pub quiet: QuietMode,
    drift: Drift,
    attn: Attention,
    feed: VecDeque<FeedItem>,
    feed_session: u32,
    active_actions: u32,
    fun_used: u32,
    allowed: HashSet<String>,
    denied: HashSet<String>,
    asked: HashSet<String>,
    claimed_offer: HashSet<String>,
    drift_items: HashMap<String, (String, u32)>,
    sorted: HashSet<String>,
    cooldown: HashMap<String, Minute>,
    seq: u64,
    rng: u64,
    /// Seconds per tick (the service ticks every 15 s). 0 means 60.
    #[serde(default)]
    pub tick_s: u32,
    /// Seconds not yet counted into the per-minute stats.
    #[serde(default)]
    acc: u32,
    /// A break the person chose; nudges wait until it ends.
    #[serde(default)]
    break_until: Option<Minute>,
    /// When the open nudge was shown. Unanswered nudges expire, so one lost nudge can't block the rest.
    #[serde(default)]
    open_at: Option<Minute>,
    /// A nudge that timed out while its card was still up; Switch on it still works.
    #[serde(default)]
    expired: Option<Nudge>,
    /// Per task, the material that was last in use (an index into its resources), so Switch lands there without asking.
    #[serde(default)]
    pub last_used: HashMap<String, usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    /// The big button: Switch, Take a break, Claim, Watch the long-form, Save.
    Primary,
    /// The quiet button: This is fine, Not now, Keep going, 5 more minutes.
    Secondary,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Outcome {
    /// Open this resume point now.
    pub open: Option<Resource>,
    /// Rewind the playing video by this many seconds.
    pub rewind: u32,
    /// Pause the playing video (a break started).
    pub pause: bool,
    /// Close the tab the person was drifting in (they answered "No, switch").
    pub close_tab: bool,
    /// Close the material tab opened in the background; it isn't needed now.
    pub drop_preload: bool,
    pub xp: u32,
    pub task: Option<String>,
}

const XP_LEVEL: u32 = 200;

/// "1:30", "12 min".
fn clock(secs: u32) -> String {
    if secs < 600 { format!("{}:{:02}", secs / 60, secs % 60) } else { format!("{} min", secs / 60) }
}

impl Engine {
    pub fn new(day: &str, seed: u64) -> Self {
        Engine {
            day: day.into(),
            tasks: vec![],
            current: None,
            plan_start: None,
            free_day: false,
            energy: "ok".into(),
            profile: Profile::default(),
            stats: Stats { level: 1, ..Default::default() },
            segments: vec![],
            sparks: vec![],
            open_nudge: None,
            expired: None,
            last_used: HashMap::new(),
            last: None,
            quiet: QuietMode::Off,
            drift: Drift::default(),
            attn: Attention::default(),
            feed: VecDeque::new(),
            feed_session: 0,
            active_actions: 0,
            fun_used: 0,
            allowed: HashSet::new(),
            denied: HashSet::new(),
            asked: HashSet::new(),
            claimed_offer: HashSet::new(),
            drift_items: HashMap::new(),
            sorted: HashSet::new(),
            cooldown: HashMap::new(),
            seq: 0,
            rng: seed | 1,
            tick_s: 60,
            acc: 0,
            break_until: None,
            open_at: None,
        }
    }

    /// Start a new day: unfinished work carries over with its resume points; counters reset.
    pub fn new_day(&mut self, day: &str) {
        let carry: Vec<Task> = self.tasks.drain(..).filter(|t| !t.done && t.kind.is_work()).map(|mut t| {
            t.main = false;
            t.start = None;
            t.on_plan_min = 0;
            t
        }).collect();
        let keep_profile = self.profile.clone();
        let keep_stats = Stats { xp: self.stats.xp, level: self.stats.level, area_xp: self.stats.area_xp.clone(), ..Default::default() };
        let sparks = std::mem::take(&mut self.sparks);
        let allowed = std::mem::take(&mut self.allowed);
        *self = Engine::new(day, self.rng);
        self.profile = keep_profile;
        self.stats = keep_stats;
        self.sparks = sparks;
        self.allowed = allowed;
        // Unfinished tasks carry over once: a task left undone several days running stays one task.
        let mut seen = std::collections::HashSet::new();
        self.tasks = carry.into_iter().filter(|t| seen.insert(t.title.trim().to_lowercase())).collect();
        self.repair();
        if let Some(t) = self.tasks.first_mut() {
            t.main = true;
        }
    }

    /// Every task gets its own id, and new ids never reuse one in the list.
    /// (Carry-overs kept their ids while the counter restarted, so new tasks could share an id with an old one.)
    pub fn repair(&mut self) {
        // The same task twice (same id and name) is a copy: keep one, with every material from both.
        let mut i = 0;
        while i < self.tasks.len() {
            if let Some(j) = (0..i).find(|&j| self.tasks[j].id == self.tasks[i].id && self.tasks[j].title == self.tasks[i].title) {
                let dup = self.tasks.remove(i);
                for r in dup.resources {
                    if !self.tasks[j].resources.contains(&r) {
                        self.tasks[j].resources.push(r);
                    }
                }
            } else {
                i += 1;
            }
        }
        let mut seen = std::collections::HashSet::new();
        let max = self.tasks.iter().filter_map(|t| t.id.strip_prefix('t')?.parse::<u64>().ok()).max().unwrap_or(0);
        self.seq = self.seq.max(max);
        for i in 0..self.tasks.len() {
            if !seen.insert(self.tasks[i].id.clone()) || self.tasks[i].id.is_empty() {
                self.seq += 1;
                self.tasks[i].id = format!("t{}", self.seq);
                seen.insert(self.tasks[i].id.clone());
            }
        }
    }

    fn rand(&mut self) -> f64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        (x >> 11) as f64 / (1u64 << 53) as f64
    }

    fn beta(&mut self, a: u32, b: u32) -> f64 {
        let mut ga = 0.0;
        for _ in 0..a { ga -= self.rand().max(1e-12).ln(); }
        let mut gb = 0.0;
        for _ in 0..b { gb -= self.rand().max(1e-12).ln(); }
        ga / (ga + gb)
    }

    fn next_id(&mut self) -> String {
        self.seq += 1;
        format!("n{}", self.seq)
    }

    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    fn task_mut(&mut self, id: &str) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|t| t.id == id)
    }

    pub fn current_task(&self) -> Option<&Task> {
        self.current.as_deref().and_then(|id| self.task(id))
    }

    pub fn work_due(&self) -> bool {
        !self.free_day && self.tasks.iter().any(|t| !t.done && t.kind.is_work())
    }

    pub fn next_work(&self) -> Option<&Task> {
        let cur = self.current.clone().unwrap_or_default();
        self.tasks.iter().filter(|t| !t.done && t.kind.is_work()).find(|t| t.id != cur).or_else(|| self.tasks.iter().find(|t| !t.done && t.kind.is_work()))
    }

    // ---------- Planning ----------

    pub fn add_task(&mut self, mut t: Task) {
        if t.id.is_empty() {
            self.seq += 1;
            t.id = format!("t{}", self.seq);
        }
        if self.tasks.is_empty() {
            t.main = true;
        }
        for r in self.profile.task_apps.get(&app_key(&t.title)).cloned().unwrap_or_default() {
            if !t.resources.contains(&r) {
                t.resources.push(r);
            }
        }
        self.tasks.push(t);
        self.layout();
    }

    pub fn remove_task(&mut self, id: &str) {
        self.tasks.retain(|t| t.id != id);
        if self.current.as_deref() == Some(id) {
            self.current = None;
        }
        self.layout();
    }

    /// Main task first, then the order given; blocks follow each other with a 10-minute gap.
    pub fn layout(&mut self) {
        self.tasks.sort_by_key(|t| !t.main);
        if let Some(mut t) = self.plan_start {
            for task in self.tasks.iter_mut() {
                task.start = Some(t);
                let len = if matches!(task.kind, Kind::Anchor | Kind::Rest) { task.mins.min(45) } else { task.mins };
                t += len as Minute + 10;
            }
        }
    }

    pub fn start_task(&mut self, id: &str, now: Minute) -> Option<Resource> {
        if self.plan_start.is_none() {
            self.plan_start = Some(now);
            self.layout();
        }
        self.current = Some(id.to_string());
        self.drift = Drift::default();
        self.attn = Attention { last_engaged: now, ..Default::default() };
        self.fun_used = 0;
        self.free_day = false;
        self.task(id).and_then(|t| t.resources.first().cloned())
    }

    pub fn set_done(&mut self, id: &str, done: bool, now: Minute) -> u32 {
        let Some(t) = self.task_mut(id) else { return 0 };
        if t.done == done {
            return 0;
        }
        t.done = done;
        let (main, area) = (t.main, t.area.clone());
        if !done {
            t.claimed_at = None;
            return 0;
        }
        t.claimed_at = Some(now);
        let xp = if main { 50 } else { 20 };
        self.gain(xp, &area);
        if self.current.as_deref() == Some(id) {
            self.current = self.next_work().map(|t| t.id.clone());
        }
        xp
    }

    pub fn gain(&mut self, xp: u32, area: &str) {
        self.stats.xp += xp;
        *self.stats.area_xp.entry(area.to_string()).or_default() += xp;
        while self.stats.xp >= XP_LEVEL {
            self.stats.xp -= XP_LEVEL;
            self.stats.level += 1;
        }
    }

    pub fn attach(&mut self, id: &str, r: Resource) {
        let mut remember = None;
        if let Some(t) = self.task_mut(id) {
            if t.resources.contains(&r) {
                return;
            }
            t.tags.push(r.title().to_string());
            if matches!(r, Resource::App { .. }) {
                remember = Some(app_key(&t.title));
            }
            t.resources.push(r.clone());
        }
        if let Some(k) = remember {
            let list = self.profile.task_apps.entry(k).or_default();
            if !list.contains(&r) {
                list.push(r);
            }
        }
    }

    /// The user chose this material: it moves to the front, so it is the one preloaded next time.
    pub fn pick_resource(&mut self, id: &str, i: usize) -> Option<Resource> {
        let t = self.task_mut(id)?;
        if i >= t.resources.len() {
            return None;
        }
        let r = t.resources.remove(i);
        t.resources.insert(0, r.clone());
        self.last_used.insert(id.to_string(), 0);
        Some(r)
    }

    /// Seconds off course right now.
    pub fn drift_secs(&self) -> u32 {
        self.drift.secs
    }

    pub fn remove_resource(&mut self, id: &str, i: usize) {
        self.last_used.remove(id);
        let Some(t) = self.task_mut(id) else { return };
        if i >= t.resources.len() {
            return;
        }
        let r = t.resources.remove(i);
        t.tags.retain(|g| g != r.title());
        let k = app_key(&t.title);
        if let Some(list) = self.profile.task_apps.get_mut(&k) {
            list.retain(|x| x != &r);
        }
    }

    /// Note which of the current task's materials is on screen.
    fn track_material(&mut self, a: &Activity) {
        let Some(id) = self.current.clone() else { return };
        let Some(t) = self.task(&id) else { return };
        let stem = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).rsplit_once('.').map_or(p, |x| x.0).to_lowercase();
        let page = |u: &str| u.split('#').next().unwrap_or(u).trim_end_matches('/').to_lowercase();
        let hit = t.resources.iter().position(|r| match r {
            Resource::Video { url, .. } => match (a.video.as_ref(), youtube_id(url)) {
                (Some(v), Some(yid)) => v.id == yid,
                _ => !a.url.is_empty() && page(&a.url) == page(url),
            },
            Resource::Web { url, .. } => !a.url.is_empty() && page(&a.url).starts_with(&page(url)),
            Resource::Pdf { path, title, .. } => (!a.url.is_empty() && page(&a.url).starts_with(&page(path))) || (!a.title.is_empty() && a.title.contains(title.as_str())),
            Resource::App { exe, title, .. } => {
                let e = stem(&a.exe);
                !e.is_empty() && (e == stem(exe) || title.to_lowercase().contains(&e) || e.contains(&title.to_lowercase()))
            }
        });
        if let Some(i) = hit {
            self.last_used.insert(id, i);
        }
    }

    /// The material the person was in when they drifted, if they were in one.
    pub fn was_using(&self, task: &str) -> Option<usize> {
        let i = *self.last_used.get(task)?;
        (i < self.task(task)?.resources.len()).then_some(i)
    }

    /// Keep each task's resume point up to date while it is being watched.
    fn track_position(&mut self, a: &Activity) {
        let Some(v) = &a.video else { return };
        let Some(id) = self.current.clone() else { return };
        if let Some(t) = self.task_mut(&id) {
            for r in t.resources.iter_mut() {
                if let Resource::Video { url, pos, dur, .. } = r {
                    if youtube_id(url).as_deref() == Some(v.id.as_str()) {
                        *pos = v.pos;
                        *dur = v.dur;
                    }
                }
            }
        }
    }

    // ---------- The minute tick ----------

    /// `tod` is the local minute of the day, used for late-night rules.
    pub fn tick(&mut self, now: Minute, tod: u32, a: &Activity, signals: &[Signal], rel: &dyn Relatedness) -> Vec<Action> {
        let out = self.tick_inner(now, tod, a, signals, rel);
        match (&self.open_nudge, self.open_at) {
            (Some(_), None) => self.open_at = Some(now),
            (None, _) => self.open_at = None,
            _ => {}
        }
        out
    }

    fn tick_inner(&mut self, now: Minute, tod: u32, a: &Activity, signals: &[Signal], rel: &dyn Relatedness) -> Vec<Action> {
        let mut out = vec![];
        let mut brk = false;
        // Ticks can be shorter than a minute: drift counts seconds, the stats count whole minutes.
        let dt = if self.tick_s == 0 { 60 } else { self.tick_s };
        self.acc += dt;
        let m = self.acc / 60;
        self.acc %= 60;
        // An unanswered nudge expires after 2 minutes. It counts as ignored: nothing is learned from it.
        if let (Some(n), Some(at)) = (&self.open_nudge, self.open_at) {
            if now - at >= 2 {
                self.cooldown.insert(n.item.clone(), now + 1);
                self.expired = self.open_nudge.take();
                self.drift.pending = 0;
                out.push(Action::DropPreload);
            }
        }
        for s in signals {
            match s {
                Signal::FeedItem { dwell, topic } => {
                    self.feed.push_back(FeedItem { t: now, dwell: *dwell, topic: topic.clone() });
                    brk = true;
                }
                Signal::Engaged => self.attn.last_engaged = now,
                Signal::ZoneHint => {}
                Signal::NaturalBreak => brk = true,
                Signal::ActiveAction => self.active_actions += 1,
                Signal::VideoEnded { id } => {
                    brk = true;
                    if let Some(t) = self.current_task().cloned() {
                        let hit = t.resources.iter().any(|r| matches!(r, Resource::Video { url, .. } if youtube_id(url).as_deref() == Some(id.as_str())));
                        if hit && !t.done && self.claimed_offer.insert(t.id.clone()) {
                            out.push(Action::Claim { task: t.id.clone(), title: t.title.clone(), detail: "The video ended".into() });
                        }
                    }
                }
            }
        }
        while self.feed.len() > 40 {
            self.feed.pop_front();
        }
        self.track_position(a);
        self.track_material(a);

        let allowed = self.allowed.clone();
        let denied = self.denied.clone();
        let tid = self.current.clone().unwrap_or_default();
        let labels = Labels {
            allowed: &|item: &str| allowed.contains(&format!("{tid}|{item}")),
            denied: &|item: &str| denied.contains(&format!("{tid}|{item}")),
        };
        let task = self.current_task().cloned();
        let c = classify(a, task.as_ref(), rel, &labels);
        self.last = Some(c.clone());

        // Day line and stats
        let engaged = now - self.attn.last_engaged < 12 && !a.away;
        let state = match c.verdict {
            Verdict::On => Some("on"),
            Verdict::Fun => Some("fun"),
            v if v.is_drift() => Some("drift"),
            // Anything else (a neutral app, a break, being away) still moves the line, just faintly.
            _ => Some("free"),
        };
        if let Some(st) = state {
            match self.segments.last_mut() {
                Some(s) if s.state == st && s.t1 >= now - 1 => s.t1 = s.t1.max(now + 1),
                _ => self.segments.push(Segment { t0: now, t1: now + 1, state: st.into() }),
            }
        }
        if c.verdict == Verdict::On && (a.video.is_none() || engaged) && m > 0 {
            self.stats.on_plan_min += m;
            if let Some(t) = &task {
                let area = t.area.clone();
                if let Some(tm) = self.task_mut(&t.id) {
                    tm.on_plan_min += m;
                }
                self.gain(m, &area);
            }
        }

        // Quiet mode for the browser
        let quiet = match (c.verdict, &task) {
            (Verdict::On, _) if a.video.is_some() => QuietMode::Lockdown,
            (v, _) if v.is_drift() => QuietMode::Drift,
            (_, Some(t)) if t.kind.is_work() && !t.done && !self.free_day => QuietMode::Focus,
            _ => QuietMode::Off,
        };
        if quiet != self.quiet {
            self.quiet = quiet;
            out.push(Action::Quiet { mode: quiet });
        }

        if self.free_day {
            return out;
        }

        // A chosen break: no nudges until it ends, then one to bring you back.
        if let Some(b) = self.break_until {
            if now < b {
                self.drift = Drift::default();
                return out;
            }
            self.break_until = None;
            if let Some(t) = &task {
                if self.open_nudge.is_none() {
                    let mut act = self.simple(NudgeKind::BreakOver, "Break", "Break's over", &format!("Back to {}?", t.title), &format!("Back to {}", short(&t.title, 22)), "5 more minutes");
                    if let Action::Nudge(n) = &mut act {
                        n.resume = t.resources.first().cloned();
                        self.open_nudge = Some(n.clone());
                    }
                    out.push(act);
                }
            }
        }

        // Back on plan after drifting: a "came back" tick
        // A quick stop on a new tab, File Explorer or the lecture doesn't reset the off-course clock:
        // it pauses, and clears only after a minute away from drift.
        if matches!(c.verdict, Verdict::On | Verdict::Free | Verdict::Fun) && self.drift.secs > 0 {
            self.drift.calm += dt;
            if self.drift.calm >= 60 || c.verdict == Verdict::Fun {
                if c.verdict == Verdict::On && self.drift.secs >= 180 {
                    self.stats.came_back.push(now);
                }
                self.drift = Drift::default();
            }
        }

        // Goal drift: step in once drift passes the limit (1:30 by default).
        if c.verdict.is_drift() {
            if let Some(t) = &task {
                self.drift.secs += dt;
                self.drift.calm = 0;
                self.stats.drift_min += m;
                self.drift_items.entry(c.item.clone()).or_insert((c.item_title.clone(), 0)).1 += m;
                let thr = self.profile.max_drift_s.max(30);
                self.drift.threshold = thr;
                let cooled = self.cooldown.get(&c.item).map_or(true, |&m| now >= m);
                // Unclear content (a random video): ask first, unless already told it isn't for this task.
                let said_no = self.denied.contains(&format!("{}|{}", t.id, c.item));
                let unclear = c.verdict == Verdict::DriftUnclear && !said_no;
                let mut ready = self.drift.secs >= thr && self.open_nudge.is_none() && cooled;
                if ready && unclear {
                    match self.drift.asked_at {
                        None if self.asked.insert(format!("{}|{}", t.id, c.item)) => {
                            self.drift.asked_at = Some(self.drift.secs);
                            // Have the material ready behind the question, so "No, switch" is instant.
                            if let (false, Some(r)) = (self.drift.preloaded, t.resources.first()) {
                                self.drift.preloaded = true;
                                out.push(Action::Preload { task: t.id.clone(), resource: r.clone() });
                            }
                            out.push(Action::Ask { task: t.id.clone(), item: c.item.clone(), title: c.item_title.clone() });
                            ready = false;
                        }
                        // No answer within 30 s: nudge anyway.
                        Some(at) if self.drift.secs < at + 30 => ready = false,
                        _ => {}
                    }
                }
                if ready {
                    self.drift.pending += dt;
                    // Wait for a natural break, but at most 30 s.
                    if brk || self.drift.asked_at.is_some() || self.drift.pending >= 30 || dt >= 60 && self.drift.pending >= 60 {
                        if let (false, Some(r)) = (self.drift.preloaded, t.resources.first()) {
                            self.drift.preloaded = true;
                            out.push(Action::Preload { task: t.id.clone(), resource: r.clone() });
                        }
                        let n = Nudge {
                            id: self.next_id(),
                            kind: NudgeKind::Drift,
                            label: "Off course".into(),
                            title: format!("{} off course", clock(self.drift.secs)),
                            body: String::new(),
                            primary: format!("Switch to {}", short(&t.title, 22)),
                            secondary: "This is fine".into(),
                            task: Some(t.id.clone()),
                            resume: t.resources.first().cloned(),
                            topic: None,
                            item: c.item.clone(),
                            off_secs: self.drift.secs,
                        };
                        self.open_nudge = Some(n.clone());
                        out.push(Action::Nudge(n));
                        self.drift.pending = 0;
                    }
                }
            }
        }

        // Gray zone: ask once
        if c.verdict == Verdict::Unclear {
            if let Some(t) = &task {
                let key = format!("{}|{}", t.id, c.item);
                if self.asked.insert(key) {
                    out.push(Action::Ask { task: t.id.clone(), item: c.item.clone(), title: c.item_title.clone() });
                }
            }
        }

        // Planned fun budget
        if c.verdict == Verdict::Fun {
            self.fun_used += m;
            if let Some(t) = &task {
                if self.fun_used >= t.mins && self.open_nudge.is_none() {
                    let next = self.next_work().cloned();
                    let n = Nudge {
                        id: self.next_id(),
                        kind: NudgeKind::FunDone,
                        label: "Planned fun".into(),
                        title: format!("Your {} minutes are up", t.mins),
                        body: next.as_ref().map(|n| format!("{} is next.", n.title)).unwrap_or_else(|| "That was the plan.".into()),
                        primary: next.as_ref().map(|n| format!("Switch to {}", short(&n.title, 22))).unwrap_or_else(|| "Done".into()),
                        secondary: "5 more minutes".into(),
                        task: next.as_ref().map(|n| n.id.clone()),
                        resume: next.as_ref().and_then(|n| n.resources.first().cloned()),
                        topic: None,
                        item: "fun".into(),
                        off_secs: 0,
                    };
                    self.open_nudge = Some(n.clone());
                    out.push(Action::Nudge(n));
                }
            }
        }

        // Attention while studying a video
        let watching = a.video.as_ref().map_or(false, |v| v.playing);
        if a.away && watching {
            self.attn.away_since.get_or_insert(now);
        } else {
            self.attn.away_since = None;
        }
        if c.verdict == Verdict::On && watching {
            self.attn.study += m;
            let idle = (now - self.attn.last_engaged).max(0) as u32;
            // Away only counts once the video has played unwatched for 3 minutes.
            let away_long = self.attn.away_since.map_or(false, |t| now - t >= 3);
            if !self.attn.zoned && self.attn.study >= 3 && (idle >= self.profile.zone_idle || away_long) {
                self.attn.zoned = true;
                self.profile.attention = ((self.profile.attention * 0.7 + self.attn.study as f32 * 0.3) * 10.0).round() / 10.0;
                if self.open_nudge.is_none() {
                    out.push(self.simple(NudgeKind::ZoneOut, "Attention", "Looks like you zoned out", "No pauses, rewinds or notes for a while.", "Rewind 2 minutes", "I'm still here"));
                }
            } else if !self.attn.offered_break && !self.attn.zoned && self.attn.study + 2 >= self.profile.attention.round() as u32 && self.open_nudge.is_none() {
                self.attn.offered_break = true;
                let body = format!("You usually drift around {} minutes in.", self.profile.attention.round());
                out.push(self.simple(NudgeKind::PreBreak, "Break", "Take 10 minutes", &body, "Start a 10-min break", "Keep going"));
            }
        }

        // Planned time passed with the work done on plan: offer a claim
        if let Some(t) = &task {
            if t.kind.is_work() && !t.done {
                if let Some(s) = t.start {
                    let tm = self.task(&t.id).map(|x| x.on_plan_min).unwrap_or(0);
                    if now >= s + t.mins as Minute && tm as f32 >= t.mins as f32 * 0.8 && self.claimed_offer.insert(t.id.clone()) {
                        out.push(Action::Claim { task: t.id.clone(), title: t.title.clone(), detail: format!("{} min on plan", tm) });
                    }
                }
            }
        }

        // Doomscrolling
        let on_feed = is_feed(&a.url);
        if m > 0 {
            self.feed_session = if on_feed { self.feed_session + m } else { self.feed_session.saturating_sub(2 * m) };
        }
        if !on_feed {
            self.active_actions = 0;
        }
        let late = (60..300).contains(&tod);
        let score = self.doom_score(now, late);
        let fun_over = task.as_ref().map_or(false, |t| t.kind == Kind::Fun && self.fun_used >= t.mins);
        let idle_ctx = task.as_ref().map_or(true, |t| t.done || matches!(t.kind, Kind::Anchor | Kind::Rest)) || fun_over;
        let cooled = self.cooldown.get("doom").map_or(true, |&m| now >= m);
        if on_feed && idle_ctx && self.open_nudge.is_none() && self.feed_session >= 6 && score >= self.profile.doom_threshold && cooled {
            if self.work_due() && !late {
                let nt = self.next_work().cloned().unwrap();
                let n = Nudge {
                    id: self.next_id(),
                    kind: NudgeKind::WorkDue,
                    label: "Off course".into(),
                    title: format!("{} off course", clock(self.feed_session * 60)),
                    body: String::new(),
                    primary: format!("Switch to {}", short(&nt.title, 22)),
                    secondary: "Not now".into(),
                    task: Some(nt.id.clone()),
                    resume: nt.resources.first().cloned(),
                    topic: None,
                    item: "doom".into(),
                    off_secs: self.feed_session * 60,
                };
                self.open_nudge = Some(n.clone());
                out.push(Action::Nudge(n));
            } else {
                let n = self.depth_nudge(late);
                self.open_nudge = Some(n.clone());
                out.push(Action::Nudge(n));
            }
        }
        out
    }

    fn simple(&mut self, kind: NudgeKind, label: &str, title: &str, body: &str, p: &str, s: &str) -> Action {
        let n = Nudge {
            id: self.next_id(),
            kind,
            label: label.into(),
            title: title.into(),
            body: body.into(),
            primary: p.into(),
            secondary: s.into(),
            task: self.current.clone(),
            resume: None,
            topic: None,
            item: format!("{kind:?}"),
            off_secs: 0,
        };
        self.open_nudge = Some(n.clone());
        Action::Nudge(n)
    }

    /// Doomscroll score, 0 to 1: short dwell, topic jumps, fast swiping, no active actions, session length, late night.
    pub fn doom_score(&self, now: Minute, late: bool) -> f32 {
        let w: Vec<&FeedItem> = self.feed.iter().rev().take(10).collect();
        if w.is_empty() {
            return 0.0;
        }
        let avg = w.iter().map(|f| f.dwell).sum::<f64>() / w.len() as f64;
        let topics: HashSet<&str> = w.iter().map(|f| f.topic.as_str()).collect();
        let rate = self.feed.iter().filter(|f| f.t > now - 3).count() as f32 / 3.0;
        let dwell = ((12.0 - avg) / 9.0).clamp(0.0, 1.0) as f32;
        let spread = (topics.len() as f32 / w.len() as f32 * 1.1).min(1.0);
        let speed = (rate / 8.0).min(1.0);
        let passive = if self.active_actions == 0 { 1.0 } else { 0.3 };
        let session = (self.feed_session as f32 / 20.0).min(1.0);
        let night = if late { 1.0 } else { 0.2 };
        0.24 * dwell + 0.2 * spread + 0.16 * speed + 0.12 * passive + 0.18 * session + 0.1 * night
    }

    fn depth_nudge(&mut self, late: bool) -> Nudge {
        let top = self.feed.iter().rev().take(12).max_by(|a, b| a.dwell.partial_cmp(&b.dwell).unwrap()).cloned();
        let mut arm = if late { "wind_down".to_string() } else {
            let mut best = ("reflect".to_string(), -1.0);
            let arms: Vec<(String, [u32; 2])> = self.profile.bandit.iter().map(|(k, v)| (k.clone(), *v)).collect();
            for (k, [a, b]) in arms {
                let v = self.beta(a, b);
                if v > best.1 { best = (k, v); }
            }
            best.0
        };
        if arm == "go_deeper" && top.as_ref().map_or(true, |t| t.dwell < 20.0) {
            arm = "reflect".into();
        }
        let id = self.next_id();
        let topic = top.as_ref().map(|t| t.topic.clone());
        let (kind, label, title, body, p, s) = match arm.as_str() {
            "go_deeper" => (NudgeKind::GoDeeper, "Instead of scrolling", format!("That {} clip held you for {}s", topic.clone().unwrap_or_default(), top.as_ref().map_or(0.0, |t| t.dwell).round()), "Want a long-form video on it instead? I'll check in when it ends.".to_string(), "Find a long-form", "Not now"),
            "recall" => (NudgeKind::Recall, "Instead of scrolling", "What were the last three clips about?".to_string(), "No pressure. Just checking how much stuck.".to_string(), "Answer", "Skip"),
            "body_break" => (NudgeKind::BodyBreak, "Instead of scrolling", "Stand up, drink some water".to_string(), "Three slow breaths, then decide what's next.".to_string(), "Done", "Not now"),
            "wind_down" => (NudgeKind::WindDown, "Wind down", "Close up for tonight?".to_string(), "Tomorrow is already set up.".to_string(), "Wind down", "Not now"),
            _ => (NudgeKind::Reflect, "Instead of scrolling", "One thought on this?".to_string(), "Write one line about what held you. It goes to Sparks.".to_string(), "Save to Sparks", "Not now"),
        };
        Nudge { id, kind, label: label.into(), title, body, primary: p.into(), secondary: s.into(), task: None, resume: None, topic, item: "doom".into(), off_secs: 0 }
    }

    // ---------- Responses ----------

    pub fn respond(&mut self, nudge_id: &str, choice: Choice, text: Option<String>, now: Minute) -> Outcome {
        // A nudge that timed out while its card stayed on screen still counts when it's answered.
        let n = match (self.open_nudge.clone().filter(|n| n.id == nudge_id), self.expired.clone().filter(|n| n.id == nudge_id)) {
            (Some(n), _) => n,
            (None, Some(n)) => n,
            _ => return Outcome::default(),
        };
        self.open_nudge = None;
        self.expired = None;
        let mut o = Outcome::default();
        let arm = match n.kind {
            NudgeKind::GoDeeper => Some("go_deeper"),
            NudgeKind::Reflect => Some("reflect"),
            NudgeKind::Recall => Some("recall"),
            NudgeKind::BodyBreak => Some("body_break"),
            _ => None,
        };
        if let Some(arm) = arm {
            let e = self.profile.bandit.entry(arm.into()).or_insert([1, 1]);
            if choice == Choice::Primary { e[0] += 1 } else { e[1] += 1 }
            self.cooldown.insert("doom".into(), now + if choice == Choice::Primary { 20 } else { 15 });
            self.feed.clear();
            self.feed_session = 0;
        }
        match (n.kind, choice) {
            (NudgeKind::Drift | NudgeKind::WorkDue | NudgeKind::FunDone, Choice::Primary) => {
                if n.kind == NudgeKind::Drift {
                    // The nudge worked; tighten slightly so it comes a little earlier.
                    self.learn_drift(0.95);
                }
                if let Some(t) = n.task.clone() {
                    self.stats.switches += 1;
                    let area = self.task(&t).map(|x| x.area.clone()).unwrap_or_default();
                    self.gain(15, &area);
                    o.xp = 15;
                    if n.kind == NudgeKind::FunDone {
                        if let Some(cur) = self.current.clone() { let _ = self.set_done(&cur, true, now); }
                    }
                    o.open = self.start_task(&t, now);
                    o.task = Some(t);
                    self.feed_session = 0;
                }
            }
            (NudgeKind::BreakOver, Choice::Primary) => {
                if let Some(t) = n.task.clone() {
                    o.open = self.task(&t).and_then(|x| x.resources.first().cloned());
                }
                self.attn = Attention { last_engaged: now, offered_break: true, ..Default::default() };
            }
            (NudgeKind::BreakOver, Choice::Secondary) => self.break_until = Some(now + 5),
            (NudgeKind::Drift, Choice::Secondary) => {
                // "This is fine": Bobbin stepped in too early for this person. Give more room next time.
                self.learn_drift(1.15);
                o.drop_preload = true;
                if n.item.starts_with("video:") || n.item.starts_with("page:") || n.item.starts_with("app:") {
                    if let Some(t) = &n.task { self.allowed.insert(format!("{}|{}", t, n.item)); }
                } else {
                    self.cooldown.insert(n.item.clone(), now + 15);
                }
                self.drift = Drift::default();
            }
            (NudgeKind::WorkDue, Choice::Secondary) => { self.cooldown.insert("doom".into(), now + 15); }
            (NudgeKind::FunDone, Choice::Secondary) => { self.fun_used = self.fun_used.saturating_sub(5); }
            (NudgeKind::PreBreak, Choice::Primary) => {
                self.attn = Attention { last_engaged: now + 10, offered_break: true, ..Default::default() };
                self.break_until = Some(now + 10);
                o.pause = true;
            }
            (NudgeKind::PreBreak, Choice::Secondary) => {
                // Kept going past the usual span: the span is longer than Bobbin thought.
                self.profile.attention = (self.profile.attention + 2.0).min(120.0);
            }
            (NudgeKind::ZoneOut, Choice::Primary) => {
                self.attn.zoned = false;
                self.attn.study = 0;
                self.attn.last_engaged = now;
                o.rewind = 120;
            }
            (NudgeKind::ZoneOut, Choice::Secondary) => {
                // A false alarm: wait longer before calling it zoning out, and undo the span drop.
                self.profile.zone_idle = (self.profile.zone_idle + 3).min(40);
                self.profile.attention = (self.profile.attention + 3.0).min(120.0);
                self.attn.zoned = false;
                self.attn.last_engaged = now;
            }
            (NudgeKind::Reflect, Choice::Primary) => {
                if let Some(t) = text.filter(|t| !t.trim().is_empty()) { self.sparks.push((now, t)); }
            }
            _ => {}
        }
        o
    }

    /// Nudge timing learns from answers, within half to triple of what the person chose.
    fn learn_drift(&mut self, f: f32) {
        let said = self.profile.max_drift_said.max(30) as f32;
        let v = (self.profile.max_drift_s as f32 * f).clamp((said * 0.5).max(30.0), (said * 3.0).min(900.0));
        self.profile.max_drift_s = v.round() as u32;
    }

    /// The answer to "Is this for <task>?"
    /// The answer to "Is this for <task>?". No means "take me back": close this tab and switch.
    pub fn answer_ask(&mut self, task: &str, item: &str, yes: bool, now: Minute) -> Outcome {
        let key = format!("{task}|{item}");
        let mut o = Outcome::default();
        if yes {
            self.allowed.insert(key);
            self.drift = Drift::default();
            o.drop_preload = true;
            return o;
        }
        self.denied.insert(key);
        if self.task(task).is_none() {
            return o;
        }
        self.learn_drift(0.95);
        self.stats.switches += 1;
        let area = self.task(task).map(|x| x.area.clone()).unwrap_or_default();
        self.gain(15, &area);
        o.xp = 15;
        o.open = self.start_task(task, now);
        o.task = Some(task.to_string());
        o.close_tab = true;
        self.open_nudge = None;
        self.feed_session = 0;
        o
    }

    /// The evening sort: useful items count as on plan next time.
    pub fn sort(&mut self, item: &str, useful: bool) {
        self.sorted.insert(item.to_string());
        if let Some(t) = self.current.clone().or_else(|| self.tasks.first().map(|t| t.id.clone())) {
            let key = format!("{t}|{item}");
            if useful { self.allowed.insert(key); } else { self.denied.insert(key); }
        }
    }

    /// Items seen while drifting, for the evening sort.
    pub fn unsorted(&self) -> Vec<(String, String, u32)> {
        let mut v: Vec<(String, String, u32)> = self.drift_items.iter().filter(|(k, _)| !self.sorted.contains(*k)).map(|(k, (t, m))| (k.clone(), t.clone(), *m)).collect();
        v.sort_by(|a, b| b.2.cmp(&a.2));
        v.truncate(5);
        v
    }
}

pub fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>().trim_end()) }
}

fn app_key(title: &str) -> String {
    title.trim().to_lowercase()
}
