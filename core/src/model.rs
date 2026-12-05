//! Plain data shared by the engine, the app and the extension bridge.
use serde::{Deserialize, Serialize};

/// Minutes since the Unix epoch. The engine works in whole minutes.
pub type Minute = i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Deep,
    Small,
    Fun,
    Anchor,
    Rest,
}

impl Kind {
    pub fn is_work(self) -> bool {
        matches!(self, Kind::Deep | Kind::Small)
    }
}

/// Where a task's material lives, plus the exact spot to return to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Resource {
    /// A web video. `pos` is seconds.
    Video { url: String, title: String, pos: f64, #[serde(default)] dur: f64 },
    /// A web page or web app (Colab, Docs, Notion). `anchor` is a sentence or heading.
    Web { url: String, title: String, #[serde(default)] anchor: String },
    /// A PDF, in the browser or on disk.
    Pdf { path: String, title: String, page: u32 },
    /// A Windows app, optionally with a file or folder.
    App { exe: String, title: String, #[serde(default)] arg: String },
}

impl Resource {
    pub fn title(&self) -> &str {
        match self {
            Resource::Video { title, .. } | Resource::Web { title, .. } | Resource::Pdf { title, .. } | Resource::App { title, .. } => title,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub area: String,
    pub kind: Kind,
    pub mins: u32,
    #[serde(default)]
    pub main: bool,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub resources: Vec<Resource>,
    /// Words that describe the task, used for relatedness.
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub claimed_at: Option<Minute>,
    /// Filled when the plan is laid out on the day line.
    #[serde(default)]
    pub start: Option<Minute>,
    /// Minutes spent on plan while this task was current.
    #[serde(default)]
    pub on_plan_min: u32,
}

/// What the person is looking at right now, as reported by the extension or the Windows collector.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Activity {
    /// "browser" or "window"
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    /// Executable name for window activity, e.g. "code.exe".
    #[serde(default)]
    pub exe: String,
    #[serde(default)]
    pub video: Option<VideoState>,
    /// Seconds since the last keyboard or mouse input.
    #[serde(default)]
    pub idle_s: u32,
    /// The video kept playing in a tab that is not in front.
    #[serde(default)]
    pub away: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct VideoState {
    pub id: String,
    pub pos: f64,
    pub dur: f64,
    pub playing: bool,
    #[serde(default)]
    pub rate: f64,
}

/// Discrete things that happened since the last tick.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Signal {
    /// One item in a feed (a Short, a Reel, a post) was on screen for `dwell` seconds.
    FeedItem { dwell: f64, topic: String },
    /// Pause, rewind, note, scroll back: signs of real engagement.
    Engaged,
    /// Skip ahead, speed up, switch away while playing: signs of zoning out.
    ZoneHint,
    /// A video ended, a swipe, a tab switch: a moment a nudge may interrupt.
    NaturalBreak,
    /// The video attached to a task reached its end.
    VideoEnded { id: String },
    /// Searching, commenting or saving inside a feed.
    ActiveAction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// No task is active, or an anchor or rest block.
    Free,
    /// A planned-fun task on one of its sites.
    Fun,
    On,
    /// Related but not clearly on plan: ask once.
    Unclear,
    /// Obvious drift (a feed during focus): short timer.
    DriftClear,
    /// Unrelated but possibly legitimate: timer follows the attention span.
    DriftUnclear,
}

impl Verdict {
    pub fn is_drift(self) -> bool {
        matches!(self, Verdict::DriftClear | Verdict::DriftUnclear)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Classified {
    pub verdict: Verdict,
    /// "rules", "relatedness", "label"
    pub layer: String,
    pub why: String,
    pub relatedness: Option<f32>,
    /// A stable key for the thing on screen, used for labels and cool-downs.
    pub item: String,
    pub item_title: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NudgeKind {
    Drift,
    WorkDue,
    FunDone,
    PreBreak,
    ZoneOut,
    GoDeeper,
    Reflect,
    Recall,
    BodyBreak,
    WindDown,
    BreakOver,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Nudge {
    pub id: String,
    pub kind: NudgeKind,
    pub label: String,
    pub title: String,
    pub body: String,
    pub primary: String,
    pub secondary: String,
    /// Task to switch to, if any.
    pub task: Option<String>,
    pub resume: Option<Resource>,
    /// Feed topic for "go deeper".
    #[serde(default)]
    pub topic: Option<String>,
    pub item: String,
    /// Seconds off course when the nudge was made; the card keeps counting up from here.
    #[serde(default)]
    pub off_secs: u32,
}

/// What the app should do after a tick.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Nudge(Nudge),
    /// Open the resume point in the background so Switch is instant.
    Preload { task: String, resource: Resource },
    /// Offer a "claim it" card for a finished task.
    Claim { task: String, title: String, detail: String },
    /// Ask once whether this item belongs to the task.
    Ask { task: String, item: String, title: String },
    /// Tell the extension which quiet mode to apply.
    Quiet { mode: QuietMode },
    /// Close any material tab opened in the background.
    DropPreload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuietMode {
    Off,
    Focus,
    Lockdown,
    Drift,
}

/// One stretch of the day line's lower lane.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Segment {
    pub t0: Minute,
    pub t1: Minute,
    /// "on", "drift" or "fun"
    pub state: String,
}
