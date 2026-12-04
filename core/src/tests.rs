use crate::*;

const DAY: i64 = 29_000_000; // an arbitrary minute

fn chem() -> Task {
    Task {
        id: "chem".into(),
        title: "Chem Ch 4: SN1 vs SN2 lecture".into(),
        area: "Academics".into(),
        kind: Kind::Deep,
        mins: 50,
        main: true,
        done: false,
        resources: vec![Resource::Video { url: "https://www.youtube.com/watch?v=chem4".into(), title: "Organic Chemistry SN1 SN2 reactions".into(), pos: 860.0, dur: 3120.0 }],
        tags: vec!["chemistry organic reaction".into()],
        claimed_at: None,
        start: None,
        on_plan_min: 0,
    }
}

fn fun() -> Task {
    Task { id: "fun".into(), title: "Social media".into(), area: "Fun".into(), kind: Kind::Fun, mins: 25, main: false, done: false, resources: vec![], tags: vec![], claimed_at: None, start: None, on_plan_min: 0 }
}

fn video(id: &str, title: &str, pos: f64, playing: bool) -> Activity {
    Activity { source: "browser".into(), url: format!("https://www.youtube.com/watch?v={id}"), title: title.into(), video: Some(VideoState { id: id.into(), pos, dur: 3120.0, playing, rate: 1.0 }), ..Default::default() }
}

fn shorts() -> Activity {
    Activity { source: "browser".into(), url: "https://www.youtube.com/shorts/abc".into(), title: "Shorts".into(), ..Default::default() }
}

fn engine() -> Engine {
    let mut e = Engine::new("2026-12-05", 42);
    e.add_task(chem());
    e.start_task("chem", DAY);
    e
}

fn nudges(a: &[Action]) -> Vec<NudgeKind> {
    a.iter().filter_map(|x| if let Action::Nudge(n) = x { Some(n.kind) } else { None }).collect()
}

#[test]
fn attached_video_is_on_plan() {
    let mut e = engine();
    let a = video("chem4", "Organic Chemistry Ch 4", 900.0, true);
    e.tick(DAY + 1, 600, &a, &[Signal::Engaged], &WordOverlap);
    assert_eq!(e.last.as_ref().unwrap().verdict, Verdict::On);
    assert_eq!(e.stats.on_plan_min, 1);
}

#[test]
fn shorts_during_study_nudges_in_five_minutes() {
    let mut e = engine();
    let mut fired = None;
    for m in 1..=8 {
        let acts = e.tick(DAY + m, 600, &shorts(), &[Signal::FeedItem { dwell: 5.0, topic: "pets".into() }], &WordOverlap);
        if nudges(&acts).contains(&NudgeKind::Drift) { fired = Some(m); break; }
    }
    assert_eq!(fired, Some(5));
}

#[test]
fn documentary_waits_for_attention_span_and_preloads() {
    let mut e = engine();
    let doc = video("otto", "The Rise and Fall of the Ottoman Empire", 0.0, true);
    let mut pre = None;
    let mut fired = None;
    for m in 1..=40 {
        let acts = e.tick(DAY + m, 600, &doc, &[], &WordOverlap);
        if pre.is_none() && acts.iter().any(|a| matches!(a, Action::Preload { .. })) { pre = Some(m) }
        if nudges(&acts).contains(&NudgeKind::Drift) { fired = Some(m); break; }
    }
    assert_eq!(pre, Some(15));
    // 25-minute threshold, then up to 3 minutes waiting for a natural break
    assert_eq!(fired, Some(27));
}

#[test]
fn switch_returns_resume_point_and_counts() {
    let mut e = engine();
    let mut id = String::new();
    for m in 1..=6 {
        for a in e.tick(DAY + m, 600, &shorts(), &[Signal::FeedItem { dwell: 4.0, topic: "memes".into() }], &WordOverlap) {
            if let Action::Nudge(n) = a { id = n.id }
        }
    }
    let o = e.respond(&id, Choice::Primary, None, DAY + 7);
    assert!(matches!(o.open, Some(Resource::Video { pos, .. }) if pos == 860.0));
    assert_eq!(e.stats.switches, 1);
}

#[test]
fn this_is_fine_allows_the_video_for_the_task() {
    let mut e = engine();
    let doc = video("benz", "Benzene structure history documentary", 0.0, true);
    let mut id = String::new();
    for m in 1..=30 {
        for a in e.tick(DAY + m, 600, &doc, &[Signal::NaturalBreak], &WordOverlap) {
            if let Action::Nudge(n) = a { id = n.id }
        }
        if !id.is_empty() { break; }
    }
    e.respond(&id, Choice::Secondary, None, DAY + 31);
    e.tick(DAY + 32, 600, &doc, &[], &WordOverlap);
    assert_eq!(e.last.as_ref().unwrap().verdict, Verdict::On);
}

#[test]
fn related_title_is_asked_once() {
    let mut e = engine();
    let a = video("tan", "Organic chemistry history of benzene", 0.0, true);
    let asks = (1..=5).flat_map(|m| e.tick(DAY + m, 600, &a, &[], &WordOverlap)).filter(|x| matches!(x, Action::Ask { .. })).count();
    assert_eq!(asks, 1);
}

#[test]
fn ended_video_offers_a_claim() {
    let mut e = engine();
    let a = video("chem4", "Organic Chemistry Ch 4", 3120.0, false);
    let acts = e.tick(DAY + 1, 600, &a, &[Signal::VideoEnded { id: "chem4".into() }], &WordOverlap);
    assert!(acts.iter().any(|x| matches!(x, Action::Claim { task, .. } if task == "chem")));
    let xp = e.set_done("chem", true, DAY + 2);
    assert_eq!(xp, 50);
}

#[test]
fn zoning_out_is_noticed_and_span_learned() {
    let mut e = engine();
    let a = video("chem4", "Organic Chemistry Ch 4", 900.0, true);
    let mut kinds = vec![];
    for m in 1..=20 {
        kinds.extend(nudges(&e.tick(DAY + m, 600, &a, &[], &WordOverlap)));
        if !kinds.is_empty() { break; }
    }
    assert_eq!(kinds, vec![NudgeKind::ZoneOut]);
    assert!(e.profile.attention < 25.0);
}

#[test]
fn planned_fun_runs_out() {
    let mut e = engine();
    e.add_task(fun());
    e.start_task("fun", DAY);
    let mut at = None;
    for m in 1..=30 {
        if nudges(&e.tick(DAY + m, 600, &shorts(), &[], &WordOverlap)).contains(&NudgeKind::FunDone) { at = Some(m); break; }
    }
    assert_eq!(at, Some(25));
}

#[test]
fn doomscroll_with_work_due_asks_to_switch_first() {
    let mut e = engine();
    e.current = None;
    let mut got = None;
    for m in 1..=15 {
        let sig: Vec<Signal> = (0..9).map(|i| Signal::FeedItem { dwell: 4.0, topic: format!("t{}", (m + i) % 7) }).collect();
        let k = nudges(&e.tick(DAY + m, 17 * 60, &shorts(), &sig, &WordOverlap));
        if !k.is_empty() { got = Some(k[0]); break; }
    }
    assert_eq!(got, Some(NudgeKind::WorkDue));
}

#[test]
fn late_night_scroll_after_work_winds_down() {
    let mut e = engine();
    e.set_done("chem", true, DAY);
    e.current = None;
    let mut got = None;
    for m in 1..=15 {
        let sig: Vec<Signal> = (0..9).map(|i| Signal::FeedItem { dwell: 4.0, topic: format!("t{}", (m + i) % 7) }).collect();
        let k = nudges(&e.tick(DAY + m, 100, &shorts(), &sig, &WordOverlap));
        if !k.is_empty() { got = Some(k[0]); break; }
    }
    assert_eq!(got, Some(NudgeKind::WindDown));
}

#[test]
fn new_day_carries_over_unfinished_work() {
    let mut e = engine();
    e.add_task(fun());
    e.new_day("2026-12-06");
    assert_eq!(e.tasks.len(), 1);
    assert!(e.tasks[0].main);
}

#[test]
fn sleep_estimate_blends_toward_real_closes() {
    let mut p = Profile::default();
    assert_eq!(p.sleep_estimate(), 23 * 60);
    p.nights = vec![1440 + 100, 1440 + 125, 1440 + 80];
    let est = p.sleep_estimate();
    assert!(est > 0 && est < 120, "estimate {est}");
}
