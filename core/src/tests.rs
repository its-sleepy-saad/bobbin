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

/// Ticks every 15 s, like the app. Returns the minute timestamp for tick k.
fn at(k: i64) -> i64 {
    DAY + k / 4
}

fn engine15() -> Engine {
    let mut e = engine();
    e.tick_s = 15;
    e
}

#[test]
fn shorts_during_study_nudge_at_one_thirty() {
    let mut e = engine15();
    let mut fired = None;
    for k in 1..=20 {
        let acts = e.tick(at(k), 600, &shorts(), &[Signal::FeedItem { dwell: 5.0, topic: "pets".into() }], &WordOverlap);
        if nudges(&acts).contains(&NudgeKind::Drift) { fired = Some(k * 15); break; }
    }
    assert_eq!(fired, Some(90));
}

#[test]
fn random_video_asks_at_one_thirty_then_nudges() {
    let mut e = engine15();
    let doc = video("otto", "The Rise and Fall of the Ottoman Empire", 0.0, true);
    let (mut pre, mut ask, mut fired) = (None, None, None);
    for k in 1..=40 {
        let acts = e.tick(at(k), 600, &doc, &[], &WordOverlap);
        if pre.is_none() && acts.iter().any(|a| matches!(a, Action::Preload { .. })) { pre = Some(k * 15) }
        if ask.is_none() && acts.iter().any(|a| matches!(a, Action::Ask { .. })) { ask = Some(k * 15) }
        if nudges(&acts).contains(&NudgeKind::Drift) { fired = Some(k * 15); break; }
    }
    // The material is readied behind the question, not before it.
    assert_eq!(pre, Some(90));
    assert_eq!(ask, Some(90));
    // No answer: 30 s later the nudge comes anyway.
    assert_eq!(fired, Some(120));
}

#[test]
fn saying_no_switches_back() {
    let mut e = engine15();
    let doc = video("otto", "The Rise and Fall of the Ottoman Empire", 0.0, true);
    for k in 1..=6 {
        e.tick(at(k), 600, &doc, &[], &WordOverlap);
    }
    // "No, switch": straight back to the lecture at its saved spot, closing the drift tab.
    let o = e.answer_ask("chem", "video:otto", false, at(7));
    assert!(o.close_tab);
    assert!(matches!(o.open, Some(Resource::Video { pos, .. }) if pos == 860.0));
    assert_eq!(e.stats.switches, 1);
    assert_eq!(e.profile.max_drift_s, 86);
}

#[test]
fn drift_limit_learns_from_answers() {
    let mut e = engine15();
    let mut id = String::new();
    for k in 1..=8 {
        for a in e.tick(at(k), 600, &shorts(), &[Signal::FeedItem { dwell: 4.0, topic: "memes".into() }], &WordOverlap) {
            if let Action::Nudge(n) = a { id = n.id }
        }
    }
    e.respond(&id, Choice::Secondary, None, at(9));
    assert_eq!(e.profile.max_drift_s, 104); // "This is fine": more room
    let mut e2 = engine15();
    for k in 1..=8 {
        for a in e2.tick(at(k), 600, &shorts(), &[Signal::FeedItem { dwell: 4.0, topic: "memes".into() }], &WordOverlap) {
            if let Action::Nudge(n) = a { id = n.id }
        }
    }
    e2.respond(&id, Choice::Primary, None, at(9));
    assert_eq!(e2.profile.max_drift_s, 86); // it worked: slightly earlier
}

#[test]
fn brief_tab_switch_is_not_zoning_out() {
    let mut e = engine();
    let mut a = video("chem4", "Organic Chemistry Ch 4", 900.0, true);
    e.tick(DAY + 1, 600, &a, &[Signal::Engaged], &WordOverlap);
    e.tick(DAY + 2, 600, &a, &[], &WordOverlap);
    e.tick(DAY + 3, 600, &a, &[], &WordOverlap);
    a.away = true;
    let acts = e.tick(DAY + 4, 600, &a, &[], &WordOverlap);
    assert!(!nudges(&acts).contains(&NudgeKind::ZoneOut));
    e.tick(DAY + 5, 600, &a, &[], &WordOverlap);
    e.tick(DAY + 6, 600, &a, &[], &WordOverlap);
    let acts = e.tick(DAY + 7, 600, &a, &[], &WordOverlap);
    assert!(nudges(&acts).contains(&NudgeKind::ZoneOut));
}

#[test]
fn rewind_and_still_here() {
    let mut e = engine();
    let a = video("chem4", "Organic Chemistry Ch 4", 900.0, true);
    let mut id = String::new();
    let mut at_m = 0;
    for m in 1..=14 {
        for x in e.tick(DAY + m, 600, &a, &[], &WordOverlap) {
            if let Action::Nudge(n) = x { if n.kind == NudgeKind::ZoneOut { id = n.id; at_m = m } }
        }
        if at_m > 0 { break; }
    }
    assert!(!id.is_empty());
    let o = e.respond(&id, Choice::Primary, None, DAY + at_m + 1);
    assert_eq!(o.rewind, 120);
    let mut e = engine();
    let mut at_m = 0;
    for m in 1..=14 {
        for x in e.tick(DAY + m, 600, &a, &[], &WordOverlap) {
            if let Action::Nudge(n) = x { if n.kind == NudgeKind::ZoneOut { id = n.id; at_m = m } }
        }
        if at_m > 0 { break; }
    }
    e.respond(&id, Choice::Secondary, None, DAY + at_m + 1);
    assert_eq!(e.profile.zone_idle, 15);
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

#[test]
fn unanswered_nudge_expires() {
    let mut e = engine15();
    for k in 1..=8 {
        e.tick(at(k), 600, &shorts(), &[Signal::FeedItem { dwell: 4.0, topic: "memes".into() }], &WordOverlap);
    }
    assert!(e.open_nudge.is_some());
    // Two minutes with no answer: it expires and Bobbin can step in again.
    let mut again = false;
    for k in 9..=24 {
        let acts = e.tick(at(k), 600, &shorts(), &[Signal::FeedItem { dwell: 4.0, topic: "memes".into() }], &WordOverlap);
        if k > 9 && nudges(&acts).contains(&NudgeKind::Drift) { again = true; }
    }
    assert!(again);
    assert_eq!(e.profile.max_drift_s, 90); // ignoring teaches nothing
}

#[test]
fn day_line_keeps_moving_in_other_apps() {
    let mut e = engine();
    let excel = Activity { source: "window".into(), exe: "EXCEL.EXE".into(), title: "Budget.xlsx - Excel".into(), ..Default::default() };
    for k in 1..=5 {
        e.tick(DAY + k, 600, &excel, &[], &WordOverlap);
    }
    let last = e.segments.last().unwrap();
    assert_eq!(last.t1, DAY + 6);
}

#[test]
fn off_course_nudge_counts_up_and_picked_material_comes_first() {
    let mut e = engine15();
    let mut found = None;
    for k in 1..=8 {
        for a in e.tick(at(k), 600, &shorts(), &[Signal::FeedItem { dwell: 4.0, topic: "memes".into() }], &WordOverlap) {
            if let Action::Nudge(n) = a { found = Some(n) }
        }
    }
    let n = found.unwrap();
    assert!(n.off_secs >= 90 && n.title.ends_with("off course") && n.body.is_empty());
    e.attach("chem", Resource::Pdf { path: "C:/notes.pdf".into(), title: "Notes".into(), page: 3 });
    assert!(matches!(e.pick_resource("chem", 1), Some(Resource::Pdf { .. })));
    assert!(matches!(e.task("chem").unwrap().resources[0], Resource::Pdf { .. }));
    e.remove_resource("chem", 0);
    assert_eq!(e.task("chem").unwrap().resources.len(), 1);
}

#[test]
fn apps_stay_with_a_task_and_quick_stops_keep_the_clock() {
    let mut e = engine();
    let code = Resource::App { exe: "C:/Apps/Code.exe".into(), title: "VS Code".into(), arg: String::new() };
    e.attach("chem", code.clone());
    e.new_day("2026-12-06");
    e.remove_task("chem");
    let mut t = chem();
    t.id = String::new();
    t.resources.clear();
    e.add_task(t);
    assert!(e.tasks[0].resources.contains(&code));

    let mut e = engine15();
    let newtab = Activity { source: "browser".into(), url: "chrome://newtab/".into(), title: "New Tab".into(), ..Default::default() };
    let doc = video("otto", "The Rise and Fall of the Ottoman Empire", 0.0, true);
    for k in 1..=3 { e.tick(at(k), 600, &shorts(), &[], &WordOverlap); }
    e.tick(at(4), 600, &newtab, &[], &WordOverlap);
    e.tick(at(5), 600, &shorts(), &[], &WordOverlap);
    let _ = doc;
    assert_eq!(e.drift_secs(), 60);
}

#[test]
fn switch_lands_on_the_material_in_use() {
    let mut e = engine();
    e.attach("chem", Resource::Web { url: "https://colab.research.google.com/drive/abc".into(), title: "Colab".into(), anchor: String::new() });
    assert_eq!(e.was_using("chem"), None);
    let colab = Activity { source: "browser".into(), url: "https://colab.research.google.com/drive/abc#scrollTo=x".into(), title: "Colab".into(), ..Default::default() };
    e.tick(DAY + 1, 600, &colab, &[], &WordOverlap);
    assert_eq!(e.was_using("chem"), Some(1));
}

#[test]
fn carried_tasks_never_share_ids_with_new_ones() {
    let mut e = engine();
    e.new_day("2026-12-06");
    let mut t = chem();
    t.id = String::new();
    e.add_task(t.clone());
    e.new_day("2026-12-07");
    e.add_task(t);
    let ids: std::collections::HashSet<_> = e.tasks.iter().map(|t| t.id.clone()).collect();
    assert_eq!(ids.len(), e.tasks.len());
}
