//! The engine: one call per minute turns what is on screen into nudges, claims and day-line segments.
use crate::classify::*;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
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
}

impl Default for Profile {
    fn default() -> Self {
        let mut bandit = HashMap::new();
        for k in ["go_deeper", "reflect", "recall", "body_break"] {
            bandit.insert(k.to_string(), [1, 1]);
        }
        bandit.insert("reflect".into(), [2, 1]);
        Profile { attention: 25.0, doom_threshold: 0.6, sleep_said: 23 * 60, wake_said: 7 * 60 + 30, nights: vec![], bandit }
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
struct Drift {
    minutes: u32,
    pending: u32,
    preloaded: bool,
    threshold: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct Attention {
    study: u32,
    last_engaged: Minute,
    zoned: bool,
    offered_break: bool,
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
    pub xp: u32,
    pub task: Option<String>,
}

const XP_LEVEL: u32 = 200;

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
        self.tasks = carry;
        if let Some(t) = self.tasks.first_mut() {
            t.main = true;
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
        if let Some(t) = self.task_mut(id) {
            t.tags.push(r.title().to_string());
            t.resources.push(r);
        }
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
        let mut out = vec![];
        let mut brk = false;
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
            _ => None,
        };
        if let Some(st) = state {
            match self.segments.last_mut() {
                Some(s) if s.state == st && s.t1 >= now - 1 => s.t1 = now + 1,
                _ => self.segments.push(Segment { t0: now, t1: now + 1, state: st.into() }),
            }
        }
        if c.verdict == Verdict::On && (a.video.is_none() || engaged) {
            self.stats.on_plan_min += 1;
            if let Some(t) = &task {
                let area = t.area.clone();
                if let Some(tm) = self.task_mut(&t.id) {
                    tm.on_plan_min += 1;
                }
                self.gain(1, &area);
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

        // Back on plan after drifting: a "came back" tick
        if c.verdict == Verdict::On {
            if self.drift.minutes >= 3 {
                self.stats.came_back.push(now);
            }
            self.drift = Drift::default();
        }
        if matches!(c.verdict, Verdict::Free | Verdict::Fun) {
            self.drift = Drift::default();
        }

        // Goal drift
        if c.verdict.is_drift() {
            if let Some(t) = &task {
                self.drift.minutes += 1;
                self.stats.drift_min += 1;
                self.drift_items.entry(c.item.clone()).or_insert((c.item_title.clone(), 0)).1 += 1;
                let thr = if c.verdict == Verdict::DriftClear { 5 } else { self.profile.attention.round() as u32 };
                self.drift.threshold = thr;
                if !self.drift.preloaded && self.drift.minutes >= (thr * 6 + 9) / 10 {
                    if let Some(r) = t.resources.first() {
                        self.drift.preloaded = true;
                        out.push(Action::Preload { task: t.id.clone(), resource: r.clone() });
                    }
                }
                let cooled = self.cooldown.get(&c.item).map_or(true, |&m| now >= m);
                if self.drift.minutes >= thr && self.open_nudge.is_none() && cooled {
                    self.drift.pending += 1;
                    if brk || self.drift.pending >= 3 {
                        let n = Nudge {
                            id: self.next_id(),
                            kind: NudgeKind::Drift,
                            label: "Off plan".into(),
                            title: format!("{} min on {}", self.drift.minutes, short(&c.item_title, 40)),
                            body: format!("You planned {}.{}", t.title, if self.drift.preloaded { " It is ready where you left it." } else { "" }),
                            primary: format!("Switch to {}", short(&t.title, 22)),
                            secondary: "This is fine".into(),
                            task: Some(t.id.clone()),
                            resume: t.resources.first().cloned(),
                            topic: None,
                            item: c.item.clone(),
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
            self.fun_used += 1;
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
                    };
                    self.open_nudge = Some(n.clone());
                    out.push(Action::Nudge(n));
                }
            }
        }

        // Attention while studying a video
        let watching = a.video.as_ref().map_or(false, |v| v.playing);
        if c.verdict == Verdict::On && watching {
            self.attn.study += 1;
            let idle = (now - self.attn.last_engaged) as u32;
            if !self.attn.zoned && (idle >= 12 || a.away) {
                self.attn.zoned = true;
                self.profile.attention = ((self.profile.attention * 0.7 + self.attn.study as f32 * 0.3) * 10.0).round() / 10.0;
                if self.open_nudge.is_none() {
                    out.push(self.simple(NudgeKind::ZoneOut, "Attention", "Looks like you zoned out", "No pauses, rewinds or notes for a while.", "Rewind 2 minutes", "Take a 10-min break"));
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
        self.feed_session = if on_feed { self.feed_session + 1 } else { self.feed_session.saturating_sub(2) };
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
                    label: "Still on today's list".into(),
                    title: format!("You've been scrolling for {} min", self.feed_session),
                    body: format!("{} is still on today's list.", nt.title),
                    primary: format!("Switch to {}", short(&nt.title, 22)),
                    secondary: "Not now".into(),
                    task: Some(nt.id.clone()),
                    resume: nt.resources.first().cloned(),
                    topic: None,
                    item: "doom".into(),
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
        Nudge { id, kind, label: label.into(), title, body, primary: p.into(), secondary: s.into(), task: None, resume: None, topic, item: "doom".into() }
    }

    // ---------- Responses ----------

    pub fn respond(&mut self, nudge_id: &str, choice: Choice, text: Option<String>, now: Minute) -> Outcome {
        let Some(n) = self.open_nudge.clone().filter(|n| n.id == nudge_id) else { return Outcome::default() };
        self.open_nudge = None;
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
            (NudgeKind::Drift, Choice::Secondary) => {
                if n.item.starts_with("video:") || n.item.starts_with("page:") || n.item.starts_with("app:") {
                    if let Some(t) = &n.task { self.allowed.insert(format!("{}|{}", t, n.item)); }
                } else {
                    self.cooldown.insert(n.item.clone(), now + 15);
                }
                self.drift = Drift::default();
            }
            (NudgeKind::WorkDue, Choice::Secondary) => { self.cooldown.insert("doom".into(), now + 15); }
            (NudgeKind::FunDone, Choice::Secondary) => { self.fun_used = self.fun_used.saturating_sub(5); }
            (NudgeKind::PreBreak, Choice::Primary) | (NudgeKind::ZoneOut, Choice::Secondary) => {
                self.attn = Attention { last_engaged: now + 10, offered_break: true, ..Default::default() };
            }
            (NudgeKind::ZoneOut, Choice::Primary) => {
                self.attn.zoned = false;
                self.attn.study = 0;
                self.attn.last_engaged = now;
            }
            (NudgeKind::Reflect, Choice::Primary) => {
                if let Some(t) = text.filter(|t| !t.trim().is_empty()) { self.sparks.push((now, t)); }
            }
            _ => {}
        }
        o
    }

    /// The answer to "Is this for <task>?"
    pub fn answer_ask(&mut self, task: &str, item: &str, yes: bool) {
        let key = format!("{task}|{item}");
        if yes { self.allowed.insert(key); } else { self.denied.insert(key); }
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
