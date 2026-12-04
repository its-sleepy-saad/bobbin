import "./style.css";
import { call, on } from "./api.js";
import { VICTORY, burst, dur, esc, hm, reduce, savedTheme, seg, setSound, setTheme, snd, soundOn } from "./fx.js";

const $ = (id) => document.getElementById(id);
let S = null;            // last state from the engine
let shown = "";          // screen currently drawn
let view = "now";        // day line view
let qtask = null;        // task that "Add material" attaches to
const app = $("app");

setTheme(savedTheme());

const AREAS = {
  Academics: ["Lectures", "Practice problems", "Revision", "Mock exam", "Notes", "Lab report"],
  Work: ["Client work", "Email", "Meetings", "Planning"],
  Research: ["Reading papers", "Experiments", "Writing"],
  Coding: ["CP practice", "Side project", "Colab notebooks"],
  Olympiad: ["Geometry", "Combinatorics", "Number theory", "Algebra"],
  Creative: ["Design", "Writing", "Music"],
  Fitness: ["Gym", "Running", "Walk"],
};
const APPS = ["YouTube", "PDF reader", "VS Code", "Colab", "Google Docs", "Notion", "Khan Academy", "10 Minute School"];
const color = (t) => (t.kind === "fun" || t.kind === "rest" || t.kind === "anchor" ? "var(--fun)" : "var(--plan)");

// ---------- Header ----------
function header() {
  return `<header class="top"><h1 class="disp">Bobbin</h1><div class="row">
    <span class="pill${S.browser ? " on" : ""}" id="bpill"><i></i>${S.browser ? "Browser connected" : `Browser code <b>${esc(S.token)}</b>`}</span>
    ${S.screen === "day" && shown !== "evening" ? '<button class="btn txt" id="toEvening">End the day</button>' : ""}
    <button class="btn txt" id="snd">${soundOn ? "Sound on" : "Sound off"}</button>
    <div class="seg" id="theme"><i></i><button data-v="dark">Dark</button><button data-v="light">Light</button></div></div></header>`;
}
function wireHeader() {
  seg($("theme"), savedTheme() === "light" ? 1 : 0, (i, b) => setTheme(b.dataset.v));
  $("snd").onclick = () => { setSound(!soundOn); $("snd").textContent = soundOn ? "Sound on" : "Sound off"; snd("tap"); };
  $("bpill").onclick = () => { if (!S.browser) navigator.clipboard?.writeText(S.token).catch(() => {}); };
  const te = $("toEvening");
  if (te) te.onclick = () => { shown = ""; draw("evening"); snd("open"); };
}
function updateHeader() {
  const p = $("bpill");
  if (!p) return;
  p.classList.toggle("on", S.browser);
  p.innerHTML = `<i></i>${S.browser ? "Browser connected" : `Browser code <b>${esc(S.token)}</b>`}`;
}

// ---------- Onboarding ----------
const ob = { step: 0, areas: ["Academics"], subs: {}, apps: ["YouTube", "PDF reader"], sleep: 30, wake: 450 };
function onboarding() {
  const steps = 1 + ob.areas.length + 3;
  const i = ob.step;
  let body = "";
  if (i === 0) {
    body = `<h2 class="disp">What are you working toward?</h2><div class="chips">${Object.keys(AREAS).map((a) => `<button class="chip${ob.areas.includes(a) ? " on" : ""}" data-area="${a}">${a}</button>`).join("")}</div>`;
  } else if (i <= ob.areas.length) {
    const a = ob.areas[i - 1], sel = ob.subs[a] || [];
    body = `<h2 class="disp">${a}: which parts?</h2><div class="chips">${AREAS[a].map((s) => `<button class="chip${sel.includes(s) ? " on" : ""}" data-sub="${esc(s)}">${esc(s)}</button>`).join("")}</div>`;
  } else if (i === ob.areas.length + 1) {
    body = `<h2 class="disp">Where do you usually work?</h2><div class="chips">${APPS.map((s) => `<button class="chip${ob.apps.includes(s) ? " on" : ""}" data-app="${esc(s)}">${esc(s)}</button>`).join("")}</div>`;
  } else if (i === ob.areas.length + 2) {
    body = `<h2 class="disp">Roughly, your day</h2>${dialHtml()}`;
  } else {
    body = `<h2 class="disp">A few quiet days first</h2><p style="font-size:18px;color:var(--sec);max-width:34em">No nudges for two days while Bobbin learns your rhythm.</p>`;
  }
  const last = i === steps - 1;
  app.innerHTML = header() + `<main class="flow"><div class="steps"><i style="width:${((i + 1) / steps) * 100}%"></i></div>${body}
    <div class="foot">${i ? '<button class="btn txt" id="back">Back</button>' : "<span></span>"}<div class="row">${last ? '<button class="btn" id="skipq">Skip, nudge me now</button><button class="btn pri" id="next">Start quiet days</button>' : '<button class="btn pri" id="next">Continue</button>'}</div></div></main>`;
  wireHeader();
  app.querySelectorAll("[data-area]").forEach((b) => b.onclick = () => { const v = b.dataset.area; ob.areas = ob.areas.includes(v) ? ob.areas.filter((x) => x !== v) : [...ob.areas, v]; if (!ob.areas.length) ob.areas = [v]; onboarding(); });
  app.querySelectorAll("[data-sub]").forEach((b) => b.onclick = () => { const a = ob.areas[i - 1], v = b.dataset.sub, l = ob.subs[a] || []; ob.subs[a] = l.includes(v) ? l.filter((x) => x !== v) : [...l, v]; b.classList.toggle("on"); snd("tap"); });
  app.querySelectorAll("[data-app]").forEach((b) => b.onclick = () => { const v = b.dataset.app; ob.apps = ob.apps.includes(v) ? ob.apps.filter((x) => x !== v) : [...ob.apps, v]; b.classList.toggle("on"); });
  if (i === ob.areas.length + 2) wireDial();
  const finish = async (skip) => {
    await call("onboard", { areas: ob.areas, subs: Object.values(ob.subs).flat(), apps: ob.apps, sleep: ob.sleep, wake: ob.wake, skipQuiet: skip });
    shown = "";
    refresh();
  };
  $("next").onclick = () => { if (last) finish(false); else { ob.step++; onboarding(); } };
  if ($("back")) $("back").onclick = () => { ob.step--; onboarding(); };
  if ($("skipq")) $("skipq").onclick = () => finish(true);
}

// Sleep dial: drawn once; only the arc and handles move.
function dialHtml() {
  return `<div class="dialw"><div class="dial"><svg id="dial" viewBox="0 0 300 300" aria-label="Sleep window"></svg><div class="mid"><b class="disp" id="slp"></b><span>sleep</span></div></div>
  <div class="hint" id="hint">Drag<svg viewBox="0 0 34 30" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6c12 0 20 6 22 18"/><path d="M20 20l5 5 4-6"/></svg></div></div>
  <div class="tiles" style="max-width:420px;margin:16px auto 0"><div class="tile" style="background:var(--plan)"><small>Bedtime</small><b class="disp" id="bedT"></b></div><div class="tile" style="background:var(--fun)"><small>Wake up</small><b class="disp" id="wakeT"></b></div></div>`;
}
function wireDial() {
  const svg = $("dial"), C = 150, R = 118;
  const pt = (m) => { const a = (m / 1440) * 2 * Math.PI - Math.PI / 2; return [C + R * Math.cos(a), C + R * Math.sin(a)]; };
  let tk = "";
  for (let h = 0; h < 24; h++) { const a = (h / 24) * 2 * Math.PI - Math.PI / 2, r1 = h % 6 ? 92 : 86; tk += `<line x1="${C + r1 * Math.cos(a)}" y1="${C + r1 * Math.sin(a)}" x2="${C + 98 * Math.cos(a)}" y2="${C + 98 * Math.sin(a)}" stroke="var(--mute)" stroke-width="${h % 6 ? 1.5 : 2.5}" stroke-linecap="round"/>`; }
  const lbl = [[0, "00"], [6, "06"], [12, "12"], [18, "18"]].map(([h, t]) => { const a = (h / 24) * 2 * Math.PI - Math.PI / 2; return `<text x="${C + 72 * Math.cos(a)}" y="${C + 72 * Math.sin(a) + 5}" text-anchor="middle" font-size="14" fill="var(--mute)">${t}</text>`; }).join("");
  const sun = '<circle r="4.5" fill="var(--card)"/>' + [0, 1, 2, 3, 4, 5, 6, 7].map((i) => { const a = (i * Math.PI) / 4; return `<line x1="${7.5 * Math.cos(a)}" y1="${7.5 * Math.sin(a)}" x2="${10 * Math.cos(a)}" y2="${10 * Math.sin(a)}" stroke="var(--card)" stroke-width="2" stroke-linecap="round"/>`; }).join("");
  svg.innerHTML = `<circle cx="150" cy="150" r="118" fill="none" stroke="var(--raise)" stroke-width="28"/><path id="arc" fill="none" stroke="var(--plan)" stroke-width="28" stroke-linecap="round"/>${tk}${lbl}
    <g class="hd" id="hBed" tabindex="0" data-h="bed" role="slider" aria-label="Bedtime"><circle class="k" r="19" fill="var(--ink)"/><path d="M4 -7a8 8 0 1 0 4 12a6.5 6.5 0 1 1 -4 -12z" fill="var(--card)"/></g>
    <g class="hd" id="hWake" tabindex="0" data-h="wake" role="slider" aria-label="Wake up"><circle class="k" r="19" fill="var(--ink)"/>${sun}</g>`;
  let drag = null, lastTxt = "", raf = 0, pend = null;
  const sl = $("slp");
  const draw = () => {
    const span = (((ob.wake - ob.sleep) % 1440) + 1440) % 1440, [x1, y1] = pt(ob.sleep), [x2, y2] = pt(ob.wake);
    $("arc").setAttribute("d", `M${x1} ${y1} A118 118 0 ${span > 720 ? 1 : 0} 1 ${x2} ${y2}`);
    $("hBed").setAttribute("transform", `translate(${x1} ${y1})`); $("hWake").setAttribute("transform", `translate(${x2} ${y2})`);
    const txt = Math.floor(span / 60) + "H" + (span % 60 ? " " + String(span % 60).padStart(2, "0") + "M" : "");
    if (txt !== lastTxt) { lastTxt = txt; sl.textContent = txt; sl.style.fontSize = ""; const maxW = svg.clientWidth * 0.37; if (sl.scrollWidth > maxW) sl.style.fontSize = Math.max(22, (44 * maxW) / sl.scrollWidth) + "px"; }
    $("bedT").textContent = hm(ob.sleep); $("wakeT").textContent = hm(ob.wake);
  };
  svg.addEventListener("pointerdown", (e) => { const h = e.target.closest(".hd"); if (!h) return; drag = h.dataset.h; h.classList.add("grab"); svg.setPointerCapture(e.pointerId); $("hint").classList.add("gone"); snd("grab"); });
  svg.addEventListener("pointermove", (e) => {
    if (!drag) return; pend = e;
    if (!raf) raf = requestAnimationFrame(() => {
      raf = 0; const r = svg.getBoundingClientRect(), x = ((pend.clientX - r.left) / r.width) * 300 - C, y = ((pend.clientY - r.top) / r.height) * 300 - C;
      let a = Math.atan2(y, x) + Math.PI / 2; if (a < 0) a += 2 * Math.PI;
      const m = (Math.round((a / (2 * Math.PI)) * 288) % 288) * 5, key = drag === "bed" ? "sleep" : "wake", old = ob[key];
      if (m !== old) { if (Math.floor(m / 60) !== Math.floor(old / 60)) snd("detent"); ob[key] = m; draw(); }
    });
  });
  const end = () => { if (!drag) return; svg.querySelectorAll(".hd").forEach((h) => h.classList.remove("grab")); drag = null; snd("settle"); };
  svg.addEventListener("pointerup", end); svg.addEventListener("pointercancel", end);
  svg.addEventListener("keydown", (e) => { const h = e.target.closest(".hd"); if (!h) return; const d = e.key === "ArrowRight" || e.key === "ArrowUp" ? 15 : e.key === "ArrowLeft" || e.key === "ArrowDown" ? -15 : 0; if (!d) return; e.preventDefault(); const key = h.dataset.h === "bed" ? "sleep" : "wake"; ob[key] = (ob[key] + d + 1440) % 1440; draw(); snd("detent"); });
  draw();
}

// ---------- Morning ----------
function chipGroups() {
  const subs = S.settings.subs && S.settings.subs.length ? S.settings.subs : AREAS.Academics;
  return [
    ["Your areas", subs.map((s) => [s, "deep", 50])],
    ["Small tasks", [["Reply to messages", "small", 25], ["Email", "small", 25], ["Errands", "small", 25]]],
    ["Planned fun", [["Social media", "fun", 25], ["YouTube, 1 video", "fun", 25], ["Games", "fun", 50]]],
    ["Anchors", [["Lunch", "anchor", 30], ["Gym", "anchor", 50], ["Prayer", "anchor", 15], ["Walk", "anchor", 25]]],
    ["Rest", [["Nap", "rest", 25], ["Nothing, on purpose", "rest", 25]]],
  ];
}
function chipsHtml(open) {
  return chipGroups().map(([g, items], gi) => `<details class="grp"${gi === 0 || open ? " open" : ""}><summary>${g}<span>${items.length}</span></summary><div class="chips">${items.map(([n, k, m]) => `<button class="chip" data-add="${esc(n)}" data-kind="${k}" data-mins="${m}">${esc(n)}</button>`).join("")}${gi === 0 ? '<div class="chip add" role="button" tabindex="0"><span>+ Your own</span><input aria-label="New task" maxlength="40"></div>' : ""}</div></details>`).join("");
}
function wireChips(host, after) {
  host.querySelectorAll("[data-add]").forEach((b) => b.onclick = async () => {
    await call("add_task", { title: b.dataset.add, kind: b.dataset.kind, mins: +b.dataset.mins, area: b.dataset.kind === "deep" ? (S.settings.areas?.[0] || "Academics") : "Life" });
    snd("add"); after && after();
  });
  const addc = host.querySelector(".chip.add");
  if (!addc) return;
  const inp = addc.querySelector("input"), lab = addc.querySelector("span");
  const open = () => { if (addc.classList.contains("typing")) return; addc.classList.add("typing"); lab.textContent = ""; inp.focus(); };
  const close = () => { addc.classList.remove("typing"); inp.value = ""; lab.textContent = "+ Your own"; };
  addc.onclick = open;
  addc.onkeydown = (e) => { if (e.target === addc && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); open(); } };
  inp.onkeydown = async (e) => {
    if (e.key === "Enter" && inp.value.trim()) { e.preventDefault(); const v = inp.value.trim(); close(); await call("add_task", { title: v, kind: "deep", mins: 50, area: S.settings.areas?.[0] || "Academics" }); snd("add"); after && after(); }
    if (e.key === "Escape") close();
  };
  inp.onblur = () => setTimeout(() => { if (!inp.value.trim()) close(); }, 120);
}
let wi = 0;
function morning() {
  const tasks = S.tasks;
  const planned = tasks.filter((t) => t.kind !== "anchor" && t.kind !== "rest").reduce((a, t) => a + t.mins, 0);
  const sleepAbs = S.profile.sleep < 12 * 60 ? S.profile.sleep + 1440 : S.profile.sleep;
  const left = S.tod < S.profile.wake ? Math.max(0, (S.profile.sleep < 720 ? S.profile.sleep : 0) - S.tod) : Math.max(0, sleepAbs - S.tod);
  app.innerHTML = header() + `<main class="flow plan"><h2 class="disp">Plan today</h2>
    <div id="plist">${tasks.length ? tasks.map((t) => `<div class="ti"><span class="dot" style="--c:${color(t)};border-color:${color(t)}"></span><span class="nm">${esc(t.title)}</span>${t.kind === "anchor" || t.kind === "rest" ? "" : `<button class="tc" data-len="${t.id}">${t.mins} min</button>`}<button class="mainb${t.main ? " on" : ""}" data-main="${t.id}">Main</button><button class="x" data-rm="${t.id}" aria-label="Remove">×</button></div>`).join("") : '<p class="empty">Tap tasks in from below.</p>'}</div>
    <p style="color:var(--sec);margin:10px 0 0">${dur(planned).toLowerCase()} planned, about ${dur(left).toLowerCase()} before your usual sleep</p>
    ${tasks.filter((t) => t.kind !== "anchor" && t.kind !== "rest").length > 5 ? '<p style="color:var(--coral);margin:4px 0 0">That is a lot. Three to five tasks works best.</p>' : ""}
    ${tasks.length ? `<div class="lbl">Start with</div><div class="wwrap"><div class="wband"></div><div class="wheel" id="wheel"><div class="pad"></div>${tasks.map((t) => `<div>${esc(t.title)}</div>`).join("")}<div class="pad"></div></div></div>` : ""}
    <div class="seg c" id="energy" style="display:grid;margin-top:16px"><i></i><button data-c="var(--fun)" data-v="low">Low energy</button><button data-c="var(--plan)" data-v="ok">OK</button><button data-c="var(--coral)" data-v="high">High</button></div>
    ${tasks.length ? `<button class="btn pri" id="go" style="width:100%;min-height:54px;margin-top:16px;font-size:17px">Start ${esc(tasks[0].title)}</button>` : ""}
    <div class="row" style="margin-top:8px"><button class="btn txt" id="same">Same as yesterday</button><button class="btn txt" id="free">Take a free day</button></div>
    <div class="lbl">Add to today</div>${chipsHtml()}</main>`;
  wireHeader();
  wireChips(app, refresh);
  app.querySelectorAll("[data-rm]").forEach((b) => b.onclick = async () => { await call("remove_task", { id: b.dataset.rm }); snd("soft"); refresh(); });
  app.querySelectorAll("[data-main]").forEach((b) => b.onclick = async () => { await call("set_main", { id: b.dataset.main }); snd("snap"); refresh(); });
  app.querySelectorAll("[data-len]").forEach((b) => b.onclick = async () => { const t = tasks.find((x) => x.id === b.dataset.len); await call("set_mins", { id: t.id, mins: t.mins === 25 ? 50 : t.mins === 50 ? 90 : 25 }); refresh(); });
  const lv = ["low", "ok", "high"].indexOf(S.energy);
  seg($("energy"), lv < 0 ? 1 : lv, (i, b) => call("set_energy", { energy: b.dataset.v }));
  $("free").onclick = async () => { await call("free_day"); snd("open"); refresh(); };
  $("same").onclick = async () => { await call("same_as_yesterday"); snd("add"); refresh(); };
  if (!tasks.length) return;
  const wh = $("wheel"), items = [...wh.children].slice(1, -1);
  wi = Math.min(wi, tasks.length - 1);
  let wraf = 0, cur = -1;
  const paint = () => {
    wraf = 0; const c = wh.scrollTop + wh.clientHeight / 2;
    items.forEach((el) => { const d = (el.offsetTop + 28 - c) / 56, ad = Math.min(Math.abs(d), 2.2); el.style.transform = `perspective(420px) rotateX(${-d * 24}deg) scale(${1 - ad * 0.07})`; el.style.opacity = 1 - ad * 0.33; });
    const i = Math.max(0, Math.min(tasks.length - 1, Math.round(wh.scrollTop / 56)));
    if (i !== cur) { if (cur >= 0) { snd("notch"); try { navigator.vibrate?.(6); } catch {} } items.forEach((el, k) => { el.classList.toggle("sel", k === i); el.classList.remove("land"); }); void items[i].offsetWidth; items[i].classList.add("land"); cur = i; wi = i; $("go").textContent = "Start " + tasks[i].title; }
  };
  wh.addEventListener("scroll", () => { if (!wraf) wraf = requestAnimationFrame(paint); });
  let dy = null, st = 0, lastY = 0, vel = 0;
  wh.addEventListener("pointerdown", (e) => { if (e.pointerType !== "mouse") return; dy = e.clientY; st = wh.scrollTop; lastY = e.clientY; vel = 0; wh.classList.add("drag"); wh.setPointerCapture(e.pointerId); });
  wh.addEventListener("pointermove", (e) => { if (dy === null) return; vel = e.clientY - lastY; lastY = e.clientY; wh.scrollTop = st - (e.clientY - dy); });
  wh.addEventListener("pointerup", () => { if (dy === null) return; dy = null; const tg = Math.max(0, Math.min(tasks.length - 1, Math.round((wh.scrollTop - vel * 6) / 56))); wh.classList.remove("drag"); wh.scrollTo({ top: tg * 56, behavior: "smooth" }); snd("settle"); });
  wh.scrollTop = wi * 56;
  paint();
  $("go").onclick = async (e) => { burst(e.currentTarget); snd("chime"); await call("start_task", { id: tasks[cur].id }); shown = ""; refresh(); };
}

// ---------- The main dashboard ----------
function dashboard() {
  app.innerHTML = header() + (S.quiet_days ? `<div class="banner"><span>Quiet days, no nudges until ${S.quiet_until ? new Date(S.quiet_until * 60000).toLocaleDateString(undefined, { weekday: "long" }) : "the day after tomorrow"}.</span><button class="btn sm" id="endq">Start nudges now</button></div>` : "") +
  `<main class="dash${S.quiet_days ? " withbanner" : ""}"><div class="col l">
    <section class="card" id="xpcard"><div class="xp"><div class="lv"><small>Level</small><div class="lvn disp"><span id="lvn"></span></div></div>
      <div><div class="xpb"><i id="xpb"></i></div><div class="row" style="justify-content:space-between"><span class="disp" style="font-size:20px" id="xpt"></span></div></div></div>
      <div class="areas" id="areas"></div><div class="learned" id="learned"></div><span class="gain disp" id="gain"></span></section>
    <section class="card" id="daycard"><div class="dl-top"><div class="row" style="gap:14px"><h2 class="disp">Today</h2><div class="seg" id="view"><i></i><button>Now</button><button>Whole day</button></div></div><span class="disp big" id="onplan"></span></div>
      <div class="lanes" id="lanes"><div class="lane" id="plan"></div><div class="lane act" id="act"></div><div class="needle" id="needle"></div></div>
      <div class="axis" id="axis"></div>
      <div class="key"><span><i style="background:var(--plan)"></i>Plan</span><span><i style="background:repeating-linear-gradient(135deg,var(--coral) 0 3px,transparent 3px 6px)"></i>Drift</span><span><i style="background:var(--fun)"></i>Fun, rest</span><span><i style="background:var(--coral);width:3px"></i>Came back</span></div>
      <div class="dstats"><div><small>Focused</small><b class="disp" id="stF"></b></div><div><small>Drift</small><b class="disp" id="stD" style="color:var(--coral)"></b></div><div><small>Came back</small><b class="disp" id="stC"></b></div><div><small>Next up</small><b class="disp" id="stN" style="font-size:22px;margin-top:10px"></b></div></div></section>
  </div><div class="col r">
    <section class="card" id="taskcard"><div class="row" style="justify-content:space-between"><h2 class="disp">Tasks</h2><span class="disp" style="font-size:20px;color:var(--sec)" id="taskcount"></span></div>
      <div id="tasklist"></div><button class="addt" id="addt">+ Add task</button><div class="scrim" id="scrim"></div>
      <div class="sheet"><div class="grab"></div><h3 class="disp">Add to today</h3>${chipsHtml()}</div></section>
    <section class="card" id="matcard"><div class="row" style="justify-content:space-between"><h2 class="disp">Add material</h2><select class="btn sm" id="qtask" aria-label="Task"></select></div>
      <input class="srch" id="q" placeholder="Search or paste a link" aria-label="Search">
      <div class="res" id="res"><div id="rows"></div><div class="fade"></div></div>
      <div class="more"><button id="moreBtn" aria-label="Show more results"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg></button></div></section>
  </div></main>`;
  wireHeader();
  if ($("endq")) $("endq").onclick = async () => { await call("end_quiet"); shown = ""; refresh(); };
  seg($("view"), view === "day" ? 1 : 0, (i) => { view = i ? "day" : "now"; drawDay(); });
  const card = $("taskcard");
  $("addt").onclick = () => { card.classList.add("open"); snd("open"); };
  $("scrim").onclick = () => { card.classList.remove("open"); snd("close"); };
  wireChips(card.querySelector(".sheet"), () => { card.classList.remove("open"); refresh(); });
  // search
  let timer = 0, open = false;
  const res = $("res"), CLOSED = 56 * 2 + 38;
  res.style.height = CLOSED + "px";
  $("q").addEventListener("focus", () => snd("focus"));
  $("q").addEventListener("input", () => { clearTimeout(timer); timer = setTimeout(search, 160); });
  $("moreBtn").onclick = () => { open = !open; res.classList.toggle("open", open); res.style.height = (open ? $("rows").scrollHeight : CLOSED) + "px"; snd(open ? "open" : "close"); };
  $("qtask").onchange = (e) => (qtask = e.target.value);
  search();
  update();
}

async function search() {
  const list = await call("search", { q: $("q")?.value || "" });
  const rows = $("rows");
  if (!rows) return;
  rows.innerHTML = list.length ? list.map((r, i) => `<div class="qr"><span class="k">${esc(r.kind)}</span><span class="n">${esc(r.name)}<small>${esc(r.detail)}</small></span><button class="btn" data-i="${i}">${r.open ? "Open" : "Add"}</button></div>`).join("") : '';
  rows.querySelectorAll("[data-i]").forEach((b) => b.onclick = async () => {
    const r = list[+b.dataset.i];
    if (r.open) { call("open_url", { url: r.open }); return; }
    if (!qtask || b.classList.contains("done")) return;
    await call("attach", { id: qtask, resource: r.resource });
    b.textContent = "Added"; b.classList.add("done"); burst(b); snd("add");
  });
}

// Update the dashboard in place so animations keep running.
function update() {
  updateHeader();
  const st = S.stats;
  // Level
  const lvn = $("lvn");
  if (lvn.textContent && +lvn.textContent < st.level) { lvn.classList.remove("up"); void lvn.offsetWidth; lvn.classList.add("up"); burst(lvn); snd("done"); }
  lvn.textContent = st.level;
  $("xpb").style.width = (st.xp / 200) * 100 + "%";
  $("xpt").textContent = st.xp + " / 200 XP";
  const areas = Object.entries(st.area_xp || {}).sort((a, b) => b[1] - a[1]).slice(0, 3), mx = Math.max(1, ...areas.map((a) => a[1]));
  const cols = ["var(--plan)", "var(--coral)", "var(--fun)"];
  $("areas").innerHTML = areas.map(([n, v], i) => `<div class="ar"><small>${esc(n)}<b>${v}</b></small><div class="b"><i style="width:${(v / mx) * 100}%;background:${cols[i]}"></i></div></div>`).join("");
  $("learned").innerHTML = `<span>Attention span <b>${Math.round(S.profile.attention)} min</b></span><span>Sleep <b>about ${hm(S.profile.sleep)}</b></span>${S.paused ? "<span><b>Paused</b></span>" : ""}`;
  // Tasks
  const list = $("tasklist");
  const have = new Map([...list.children].map((el) => [el.dataset.id, el]));
  const work = S.tasks.filter((t) => t.kind === "deep" || t.kind === "small");
  for (const t of S.tasks) {
    let el = have.get(t.id);
    if (!el) {
      el = document.createElement("div");
      el.className = "item" + (shownOnce ? " in" : "");
      el.dataset.id = t.id;
      el.innerHTML = `<div><div class="ti"><button class="dot" aria-label="Mark done">${VICTORY}</button><span class="nm"></span><em class="len"></em><button class="go">Open</button><button class="x" aria-label="Remove">×</button></div></div>`;
      el.querySelector(".dot").onclick = async (e) => { const btn = e.currentTarget, done = !el.querySelector(".ti").classList.contains("done"); el.querySelector(".ti").classList.toggle("done", done); if (done) { burst(btn); snd("done"); } else snd("soft"); const xp = await call("set_done", { id: t.id, done }); if (xp) gain(xp); refresh(); };
      el.querySelector(".go").onclick = async () => { await call("start_task", { id: t.id }); snd("chime"); refresh(); };
      el.querySelector(".x").onclick = async () => { el.classList.add("out"); snd("soft"); await call("remove_task", { id: t.id }); setTimeout(() => el.remove(), 160); };
      list.appendChild(el);
      if (shownOnce) { requestAnimationFrame(() => requestAnimationFrame(() => el.classList.remove("in"))); list.scrollTo({ top: list.scrollHeight, behavior: "smooth" }); }
    }
    have.delete(t.id);
    el.querySelector(".dot").style.setProperty("--c", color(t));
    el.querySelector(".dot").style.borderColor = color(t);
    el.querySelector(".nm").innerHTML = esc(t.title) + (t.id === S.current && !t.done ? ' <span class="now">Now</span>' : "");
    el.querySelector(".len").textContent = t.mins + " min";
    el.querySelector(".ti").classList.toggle("done", !!t.done);
    el.querySelector(".go").style.display = t.done || t.id === S.current ? "none" : "";
  }
  for (const el of have.values()) el.remove();
  $("taskcount").textContent = S.tasks.filter((t) => t.done).length + " / " + S.tasks.length;
  // Material target
  const sel = $("qtask");
  if (!qtask || !work.find((t) => t.id === qtask)) qtask = (work.find((t) => t.id === S.current) || work[0] || {}).id || null;
  sel.innerHTML = work.length ? work.map((t) => `<option value="${t.id}"${t.id === qtask ? " selected" : ""}>${esc(t.title)}</option>`).join("") : "<option>Add a task first</option>";
  drawDay();
  shownOnce = true;
}
let shownOnce = false;
function gain(n) { const g = $("gain"); if (!g) return; g.textContent = "+" + n; g.classList.remove("go"); void g.offsetWidth; g.classList.add("go"); }

// Day line: epoch minutes mapped onto a window of the local day.
const segEls = [];
function drawDay() {
  if (!$("plan")) return;
  const now = S.now, local = (m) => m + S.offset;
  const base = Math.floor(local(now - 240) / 1440) * 1440 - S.offset; // local midnight of the planning day, in epoch minutes
  const wake = base + S.profile.wake, sleep = base + (S.profile.sleep < 12 * 60 ? S.profile.sleep + 1440 : S.profile.sleep);
  let [a, z] = view === "day" ? [wake, Math.max(sleep, wake + 600)] : [now - 90, now + 270];
  if (view === "now" && S.plan_start && S.plan_start > a && S.plan_start < now) a = Math.max(a, S.plan_start - 30);
  if (view === "now") z = a + 360;
  const P = (t) => ((t - a) / (z - a)) * 100;
  const pl = $("plan");
  pl.innerHTML = S.tasks.filter((t) => t.start).map((t) => { const len = t.kind === "anchor" || t.kind === "rest" ? Math.min(t.mins, 45) : t.mins; return `<div class="blk ${t.kind === "deep" || t.kind === "small" ? "p" : "f"}${t.done ? " done" : ""}" style="left:${P(t.start)}%;width:${Math.max(0.5, P(t.start + len) - P(t.start))}%" title="${esc(t.title)}">${esc(t.title)}</div>`; }).join("");
  const act = $("act");
  S.segments.forEach((s, i) => { let el = segEls[i]; if (!el || !el.isConnected) { el = document.createElement("div"); act.appendChild(el); segEls[i] = el; } el.className = "sg " + s.state; el.style.left = P(s.t0) + "%"; el.style.width = Math.max(0.2, P(s.t1) - P(s.t0)) + "%"; });
  document.querySelectorAll("#lanes .tick").forEach((t) => t.remove());
  for (const t of S.stats.came_back || []) { const i = document.createElement("i"); i.className = "tick"; i.style.left = P(t) + "%"; $("lanes").appendChild(i); }
  $("needle").style.left = Math.max(0, Math.min(100, P(now))) + "%";
  const step = z - a <= 480 ? 60 : z - a <= 900 ? 120 : 180;
  let ax = "";
  for (let t = Math.ceil((a + 20 + S.offset) / step) * step - S.offset; t < z - 15; t += step) ax += `<span style="left:${P(t)}%">${hm(t + S.offset)}</span>`;
  $("axis").innerHTML = ax;
  const on = S.stats.on_plan_min;
  $("onplan").innerHTML = `${dur(on)}<small>on plan</small>`;
  $("stF").textContent = dur(on);
  $("stD").textContent = S.stats.drift_min + "M";
  $("stC").textContent = (S.stats.came_back || []).length;
  const next = S.tasks.find((t) => !t.done && t.id !== S.current);
  $("stN").textContent = next ? next.title + (next.start ? " " + hm(Math.max(next.start, now) + S.offset) : "") : "Nothing left";
}

// ---------- Evening ----------
function evening() {
  const items = (S.unsorted || []).map(([item, title, mins], i) => ({ item, title, mins, c: ["var(--plan)", "var(--coral)", "var(--fun)"][i % 3] }));
  const mainT = S.tasks.find((t) => t.main);
  app.innerHTML = header() + `<main class="flow"><h2 class="disp">Looking back</h2>
    <p style="font-size:18px;margin:0">On plan for <b>${dur(S.stats.on_plan_min).toLowerCase()}</b>. You came back <b>${(S.stats.came_back || []).length}</b> times${mainT ? `, and your main task is ${mainT.done ? "done" : "still open"}` : ""}.</p>
    <div${items.length ? "" : ' hidden'}><div class="lbl" style="margin-top:28px">Sort a few things</div>
    <div class="stack" id="stack"></div>
    <div class="sortbar"><button class="btn" id="distr">← Distraction</button><span>Was it helpful or a distraction?</span><button class="btn" id="useful">Useful →</button></div></div>
    ${S.sparks.length ? `<div class="lbl" style="margin-top:28px">Sparks</div>${S.sparks.map(([t, s]) => `<div class="spark">${esc(s)}<small>${new Date(t * 60000).toLocaleDateString()}</small></div>`).join("")}` : ""}
    <div class="lbl" style="margin-top:28px">Tomorrow</div><p style="margin:0">${esc(S.tasks.filter((t) => !t.done && (t.kind === "deep" || t.kind === "small")).map((t) => t.title).join(", ") || "Nothing left over")}</p>
    <div class="foot"><button class="btn txt" id="backday">Back to today</button><button class="btn pri" id="tomorrow">Set up tomorrow</button></div></main>`;
  wireHeader();
  const stack = $("stack");
  let cards = [];
  stack.innerHTML = '<div class="done-msg">All sorted</div>';
  cards = items.map((x) => { const d = document.createElement("div"); d.className = "sc"; d.style.background = x.c; d.innerHTML = `<b class="disp">${esc(x.title)}</b><small>${x.mins} min</small><span class="stamp"></span>`; d.dataset.item = x.item; stack.appendChild(d); return d; });
  const lay = () => cards.forEach((c, i) => { c.style.zIndex = 10 - i; c.style.transform = i ? `translateY(${i * 8}px) scale(${1 - i * 0.04})` : "none"; c.style.opacity = i > 2 ? 0 : 1; });
  const fling = (dir, btn) => { const c = cards.shift(); if (!c) return; c.style.transform = `translateX(${dir * 120}%) rotate(${dir * 10}deg)`; c.style.opacity = 0; if (dir > 0) burst(btn || $("useful")); snd(dir > 0 ? "useful" : "trash"); call("sort", { item: c.dataset.item, useful: dir > 0 }); setTimeout(() => c.remove(), 300); lay(); };
  lay();
  $("useful").onclick = (e) => fling(1, e.currentTarget);
  $("distr").onclick = () => fling(-1);
  let sx = null, sc = null;
  stack.addEventListener("pointerdown", (e) => { sc = cards[0]; if (!sc || !sc.contains(e.target)) return; sx = e.clientX; sc.style.transition = "none"; sc.setPointerCapture(e.pointerId); });
  stack.addEventListener("pointermove", (e) => { if (sx === null) return; const dx = e.clientX - sx; sc.style.transform = `translateX(${dx}px) rotate(${dx / 20}deg)`; const s = sc.querySelector(".stamp"); s.textContent = dx > 0 ? "Useful" : "Distraction"; s.style.opacity = Math.min(1, Math.abs(dx) / 80); });
  stack.addEventListener("pointerup", (e) => { if (sx === null) return; const dx = e.clientX - sx; sx = null; sc.style.transition = ""; if (Math.abs(dx) > 80) fling(Math.sign(dx), $("useful")); else { sc.style.transform = "none"; sc.querySelector(".stamp").style.opacity = 0; } });
  $("backday").onclick = () => { shown = ""; draw(S.screen); };
  $("tomorrow").onclick = async () => { await call("new_day"); snd("chime"); shown = ""; refresh(); };
}

// ---------- Claim card inside the app ----------
const claimEl = document.createElement("div");
claimEl.className = "claim";
claimEl.innerHTML = `<span class="vb">${VICTORY}</span><div><b class="disp" id="claimT"></b><small id="claimS"></small></div><button class="btn txt" id="claimNo">Not yet</button><button class="btn pri" id="claimYes">Claim</button>`;
document.body.appendChild(claimEl);
let claimTask = null;
on("claim", (m) => { claimTask = m.task; $("claimT").textContent = m.title + " done"; $("claimS").textContent = m.detail; claimEl.classList.add("show"); snd("open"); });
$("claimYes").onclick = async (e) => { burst(e.currentTarget); snd("done"); const xp = await call("set_done", { id: claimTask, done: true }); if (xp) gain(xp); setTimeout(() => claimEl.classList.remove("show"), 420); refresh(); };
$("claimNo").onclick = () => { claimEl.classList.remove("show"); snd("close"); };

// ---------- Router ----------
function draw(screen) {
  shown = screen;
  shownOnce = false;
  segEls.length = 0;
  if (screen === "onboarding") onboarding();
  else if (screen === "morning") morning();
  else if (screen === "evening") evening();
  else dashboard();
}
async function refresh() {
  S = await call("state");
  if (shown === "evening") return;
  if (S.screen !== shown) draw(S.screen);
  else if (shown === "day") update();
  else if (shown === "morning") morning();
}
on("state", (st) => {
  S = st;
  if (shown === "day") update();
  else if (S.screen !== shown && shown !== "evening" && shown !== "onboarding") draw(S.screen);
  else updateHeader();
});
refresh();
