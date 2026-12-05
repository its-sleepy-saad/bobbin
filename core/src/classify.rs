//! Layer 0 (rules) and layer 1 (relatedness). Layer 2, the local LLM, plugs in behind `Relatedness`
//! for gray-zone cases in a later build.
use crate::model::*;
use std::collections::HashSet;

/// Scores how related a page or window title is to a task, 0 to 1.
/// The default is word overlap; the embedding model replaces it without touching the engine.
pub trait Relatedness: Send + Sync {
    fn score(&self, text: &str, task: &Task) -> f32;
}

pub struct WordOverlap;

const STOP: &[&str] = &[
    "the", "and", "for", "with", "from", "this", "that", "your", "you", "are", "how", "what", "why", "full", "part",
    "lecture", "video", "official", "youtube", "watch", "episode", "new", "best", "into", "about", "its", "his", "her",
    "will", "can", "all", "one", "two", "three", "min", "mins", "minutes", "google", "chrome", "edge", "microsoft",
];

pub fn words(s: &str) -> HashSet<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 3 && !STOP.contains(w))
        .map(|w| {
            let w = w.trim_end_matches("ing");
            if w.len() > 4 && w.ends_with('s') { w[..w.len() - 1].to_string() } else { w.to_string() }
        })
        .collect()
}

impl Relatedness for WordOverlap {
    fn score(&self, text: &str, task: &Task) -> f32 {
        let a = words(text);
        let mut b = words(&task.title);
        for t in &task.tags {
            b.extend(words(t));
        }
        for r in &task.resources {
            b.extend(words(r.title()));
        }
        if a.is_empty() || b.is_empty() {
            return 0.0;
        }
        let inter = a.intersection(&b).count() as f32;
        (inter / (a.len().min(b.len()) as f32)).min(1.0)
    }
}

pub const FEEDS: &[&str] = &["facebook.com", "instagram.com", "reddit.com", "x.com", "twitter.com", "tiktok.com"];

pub fn host(url: &str) -> String {
    let s = url.split("://").nth(1).unwrap_or(url);
    let h = s.split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    h.trim_start_matches("www.").trim_start_matches("m.").to_string()
}

pub fn is_feed(url: &str) -> bool {
    let h = host(url);
    if h.ends_with("youtube.com") && url.contains("/shorts") {
        return true;
    }
    FEEDS.iter().any(|f| h == *f || h.ends_with(&format!(".{f}")))
}

pub fn is_youtube_home(url: &str) -> bool {
    let h = host(url);
    if !h.ends_with("youtube.com") {
        return false;
    }
    let path = url.split("youtube.com").nth(1).unwrap_or("");
    path.is_empty() || path == "/" || path.starts_with("/?") || path.starts_with("/feed")
}

pub fn youtube_id(url: &str) -> Option<String> {
    if let Some(q) = url.split("v=").nth(1) {
        return Some(q.split(['&', '#']).next().unwrap_or("").to_string()).filter(|s| !s.is_empty());
    }
    if host(url) == "youtu.be" {
        return url.rsplit('/').next().map(|s| s.split(['?', '#']).next().unwrap_or("").to_string());
    }
    None
}

fn strip(url: &str) -> String {
    let s = url.split(['?', '#']).next().unwrap_or(url);
    s.split("://").nth(1).unwrap_or(s).trim_start_matches("www.").trim_end_matches('/').to_lowercase()
}

/// Does what is on screen match one of the task's resources?
pub fn matches_resource(a: &Activity, task: &Task) -> bool {
    task.resources.iter().any(|r| match r {
        Resource::Video { url, .. } => {
            let want = youtube_id(url);
            let have = a.video.as_ref().map(|v| v.id.clone()).or_else(|| youtube_id(&a.url));
            match (want, have) {
                (Some(w), Some(h)) => w == h,
                _ => !a.url.is_empty() && strip(url) == strip(&a.url),
            }
        }
        Resource::Web { url, .. } => !a.url.is_empty() && strip(&a.url).starts_with(&strip(url)),
        Resource::Pdf { path, title, .. } => {
            let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_lowercase();
            let t = a.title.to_lowercase();
            (!name.is_empty() && (t.contains(&name) || a.url.to_lowercase().contains(&name))) || (!title.is_empty() && t.contains(&title.to_lowercase()))
        }
        Resource::App { exe, arg, title } => {
            let stem = |s: &str| s.rsplit(['/', '\\']).next().unwrap_or(s).to_lowercase().trim_end_matches(".exe").trim_end_matches(".lnk").to_string();
            let same = !a.exe.is_empty() && stem(&a.exe) == stem(exe);
            let last = arg.rsplit(['/', '\\']).find(|s| !s.is_empty()).unwrap_or("").to_lowercase();
            let t = a.title.to_lowercase();
            (same && (last.is_empty() || t.contains(&last))) || (!title.is_empty() && a.source == "window" && t.contains(&title.to_lowercase()))
        }
    })
}

pub fn item_key(a: &Activity) -> (String, String) {
    if let Some(v) = &a.video {
        return (format!("video:{}", v.id), a.title.clone());
    }
    if a.source == "window" {
        return (format!("app:{}:{}", a.exe.to_lowercase(), a.title), a.title.clone());
    }
    if is_feed(&a.url) {
        return (format!("feed:{}", host(&a.url)), host(&a.url));
    }
    (format!("page:{}", strip(&a.url)), a.title.clone())
}

pub struct Labels<'a> {
    pub allowed: &'a dyn Fn(&str) -> bool,
    pub denied: &'a dyn Fn(&str) -> bool,
}

/// Decide what the person is doing relative to the current task.
/// Tools that are neither work nor drift: switching to them never counts against you.
pub const NEUTRAL_APPS: &[&str] = &[
    "explorer.exe", "taskmgr.exe", "snippingtool.exe", "screenclippinghost.exe", "fpilot.exe", "shellexperiencehost.exe",
    "searchhost.exe", "searchapp.exe", "startmenuexperiencehost.exe", "lockapp.exe", "systemsettings.exe", "notepad.exe",
    "calc.exe", "calculatorapp.exe", "mspaint.exe", "textinputhost.exe", "sharex.exe", "everything.exe", "files.exe",
    "lightshot.exe", "control.exe", "mmc.exe", "rundll32.exe", "openwith.exe", "pickerhost.exe",
];

pub fn classify(a: &Activity, task: Option<&Task>, rel: &dyn Relatedness, labels: &Labels) -> Classified {
    let (item, item_title) = item_key(a);
    let out = |verdict, layer: &str, why: &str, r: Option<f32>| Classified {
        verdict,
        layer: layer.into(),
        why: why.into(),
        relatedness: r,
        item: item.clone(),
        item_title: item_title.clone(),
    };
    let Some(task) = task.filter(|t| !t.done) else {
        return out(Verdict::Free, "rules", "No active task", None);
    };
    match task.kind {
        Kind::Fun => {
            let ok = is_feed(&a.url) || host(&a.url).ends_with("youtube.com");
            return out(if ok { Verdict::Fun } else { Verdict::Free }, "rules", "Planned fun", None);
        }
        Kind::Anchor | Kind::Rest => return out(Verdict::Free, "rules", "Anchor or rest block", None),
        _ => {}
    }
    let blank = a.url.is_empty() && a.title.is_empty() && a.exe.is_empty();
    if blank {
        return out(Verdict::Free, "rules", "Nothing in front", None);
    }
    if matches_resource(a, task) {
        return out(Verdict::On, "rules", "Material attached to this task", Some(1.0));
    }
    if (labels.allowed)(&item) {
        return out(Verdict::On, "label", "You said this is fine for this task", Some(1.0));
    }
    if a.source == "window" && a.exe.eq_ignore_ascii_case("bobbin.exe") {
        return out(Verdict::Free, "rules", "Bobbin itself", None);
    }
    if a.source == "window" && NEUTRAL_APPS.iter().any(|x| a.exe.eq_ignore_ascii_case(x)) {
        return out(Verdict::Free, "rules", "A system tool", None);
    }
    if a.url.starts_with("chrome://") || a.url.starts_with("edge://") || a.url.starts_with("about:") || a.title == "New Tab" || a.title == "New tab" {
        return out(Verdict::Free, "rules", "A browser page", None);
    }
    if is_feed(&a.url) {
        return out(Verdict::DriftClear, "rules", "Feed during a focus block", None);
    }
    if is_youtube_home(&a.url) {
        return out(Verdict::DriftUnclear, "rules", "Browsing the home feed", None);
    }
    let r = rel.score(&a.title, task);
    if (labels.denied)(&item) {
        return out(Verdict::DriftUnclear, "label", "You said this is not for this task", Some(r));
    }
    if r >= 0.67 {
        out(Verdict::On, "relatedness", "Close to the task", Some(r))
    } else if r >= 0.2 {
        out(Verdict::Unclear, "relatedness", "Related but not clearly on plan", Some(r))
    } else {
        out(Verdict::DriftUnclear, "relatedness", "Unrelated to the task", Some(r))
    }
}
