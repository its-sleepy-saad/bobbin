import "./style.css";
import bobby from "./bobby.png";
import { call, on, win } from "./api.js";
import { ICON, THEMES, VICTORY, burst, dur, esc, h12, pb, reveal, savedTheme, seg, setSound, setTheme, snd, soundOn } from "./fx.js";

const $ = (id) => document.getElementById(id);
let S = null;            // last state from the engine
let shown = "";          // screen currently drawn
let view = "now";        // day line view
let qtask = null;        // task that "Add material" attaches to
const app = $("app");

setTheme(savedTheme());
document.addEventListener("visibilitychange", () => document.documentElement.classList.toggle("hidden-app", document.hidden));

// ---------- Options ----------
const AREAS = {
  Studies: ["Lectures", "Homework", "Practice problems", "Revision", "Reading", "Notes", "Assignments", "Mock tests", "Exam prep", "Projects", "Lab work"],
  Work: ["Deep work", "Email", "Meetings", "Planning", "Writing", "Reports", "Client work", "Calls", "Admin", "Research"],
  ECA: ["Olympiad prep", "Competitions", "Debate", "Clubs", "Sports practice", "Music practice", "Volunteering", "Model UN", "Robotics", "Event planning"],
  Creative: ["Drawing", "Design", "Writing", "Music", "Video editing", "Photography", "Crafts", "Content"],
  Health: ["Workout", "Running", "Walk", "Yoga", "Meditation", "Cooking", "Sleep routine", "Sports"],
  Home: ["Chores", "Errands", "Groceries", "Cleaning", "Bills", "Family time", "Cooking"],
  Skills: ["Coding", "Languages", "Online course", "Reading books", "Instrument", "Public speaking", "Typing"],
};
const APPS = ["Browser", "YouTube", "PDF reader", "Word", "Excel", "PowerPoint", "Google Docs", "Notion", "OneNote", "VS Code", "Figma", "Zoom", "Teams", "Spotify", "Kindle"];
const FOCUS = [[15, "15 min"], [25, "25 min"], [45, "45 min"], [60, "1 hour"], [90, "90 min"]];
const DRIFT = [[30, "30 sec"], [60, "1 min"], [90, "1 min 30 sec"], [180, "3 min"], [300, "5 min"]];
const SHORT = { combinatorics: "Combi", "number theory": "NT", geometry: "Geo", algebra: "Alg", chemistry: "Chem", physics: "Phys", biology: "Bio", mathematics: "Math", "higher math": "HMath", "competitive programming": "CP", programming: "Code", coding: "Code", english: "Eng", literature: "Lit", history: "Hist", geography: "Geog", economics: "Econ", accounting: "Acct", statistics: "Stats", "computer science": "CS", "machine learning": "ML", research: "Rsrch", creative: "Create", academics: "Acad", studies: "Study", olympiad: "Oly", "olympiad prep": "Oly", languages: "Lang" };
const shortName = (a) => {
  const own = S?.settings?.shorts?.[a];
  if (own) return own;
  const k = a.toLowerCase().trim();
  if (SHORT[k]) return SHORT[k];
  if (a.length <= 8) return a;
  const w = a.split(/\s+/).filter(Boolean);
  if (w.length > 1 && w.length <= 4) return w.map((x) => x[0].toUpperCase()).join("");
  return a.slice(0, 6);
};
const color = (t) => (t.kind === "fun" || t.kind === "rest" || t.kind === "anchor" ? "var(--fun)" : "var(--plan)");
const isWork = (t) => t.kind === "deep" || t.kind === "small";

// ---------- Title bar ----------
function titlebar() {
  const end = S.screen === "day" && shown !== "evening" ? '<button class="pb red sm" id="endday">End day</button>' : "";
  const onb = S.settings.onboarded;
  const brand = shown === "onboarding" ? "" : '<span class="wm" data-tauri-drag-region>bobbin</span>';
  return `<header class="tb" data-tauri-drag-region>${brand}<div class="sp" data-tauri-drag-region></div>${end}
    ${onb ? `<button class="ib" id="gear" aria-label="Settings">${ICON.gear}${S.browser ? "" : '<i class="bd"></i>'}</button>` : ""}
    <div class="wc"><button class="mn" aria-label="Minimise"><svg viewBox="0 0 10 10"><path d="M2 5h6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg></button><button class="mx" aria-label="Maximise"><svg viewBox="0 0 10 10"><rect x="2.2" y="2.2" width="5.6" height="5.6" rx="1" fill="none" stroke="currentColor" stroke-width="1.4"/></svg></button><button class="cl" aria-label="Close"><svg viewBox="0 0 10 10"><path d="M2.5 2.5l5 5M7.5 2.5l-5 5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg></button></div></header>`;
}
function wireTitlebar() {
  const tb = app.querySelector(".tb");
  tb.querySelector(".mn").onclick = () => win("min");
  tb.querySelector(".mx").onclick = () => win("max");
  tb.querySelector(".cl").onclick = () => win("close");
  tb.addEventListener("dblclick", (e) => { if (e.target.hasAttribute("data-tauri-drag-region")) win("max"); });
  if ($("gear")) $("gear").onclick = openSettings;
  if ($("endday")) $("endday").onclick = () => confirmEnd();
}
function updateTitlebar() {
  const g = $("gear");
  if (!g) return;
  const has = !!g.querySelector(".bd");
  if (!S.browser && S.settings.onboarded && !has) g.insertAdjacentHTML("beforeend", '<i class="bd"></i>');
  if (S.browser && has) g.querySelector(".bd").remove();
}

// ---------- Shared pieces ----------
function codeBtn(id) {
  return `<button class="code" id="${id}" aria-label="Copy browser code">${esc(S.token)}${ICON.copy}</button>`;
}
function wireCode(id) {
  const b = $(id);
  if (!b) return;
  b.onclick = async () => {
    try { await navigator.clipboard.writeText(S.token); } catch {}
    b.classList.add("ok"); b.innerHTML = `Copied${ICON.check}`; snd("add");
    setTimeout(() => { b.classList.remove("ok"); b.innerHTML = `${esc(S.token)}${ICON.copy}`; }, 1400);
  };
}
const statusHtml = () => `<span class="status${S.browser ? " on" : ""}" id="bstat"><i></i>${S.browser ? "Browser connected" : "Waiting for the browser"}</span>`;

/** A chip list where one or many can be picked, with an "Other" chip that turns into a text box. */
function pickChips(list, selected, { multi = true, other = true, onChange } = {}) {
  const id = "c" + Math.random().toString(36).slice(2, 8);
  setTimeout(() => {
    const host = $(id);
    if (!host) return;
    const toggle = (b) => {
      const v = b.dataset.v;
      if (multi) { const i = selected.indexOf(v); if (i >= 0) selected.splice(i, 1); else selected.push(v); }
      else { selected.splice(0, selected.length, v); host.querySelectorAll(".chip[data-v]").forEach((x) => x.classList.toggle("on", x === b)); }
      const on = selected.includes(v);
      b.classList.toggle("on", on);
      b.classList.remove("pop"); void b.offsetWidth; if (on) b.classList.add("pop");
      snd(on ? "tap" : "soft");
      onChange && onChange();
    };
    host.querySelectorAll(".chip[data-v]").forEach((b) => (b.onclick = () => toggle(b)));
    const add = host.querySelector(".chip.add");
    if (add) typingChip(add, (v) => {
      if (!list.includes(v)) list.push(v);
      const b = document.createElement("button");
      b.className = "chip"; b.dataset.v = v; b.textContent = v;
      add.before(b); b.onclick = () => toggle(b);
      if (!selected.includes(v)) toggle(b);
    }, "Other");
  });
  return `<div class="chips" id="${id}">${list.map((v) => `<button class="chip${selected.includes(v) ? " on" : ""}" data-v="${esc(v)}">${esc(v)}</button>`).join("")}${other ? '<div class="chip add" role="button" tabindex="0"><span>+ Other</span><input aria-label="Other" maxlength="40"></div>' : ""}</div>`;
}
function typingChip(addc, onAdd, label) {
  const inp = addc.querySelector("input"), lab = addc.querySelector("span");
  const open = () => { if (addc.classList.contains("typing")) return; addc.classList.add("typing"); lab.textContent = ""; inp.focus(); snd("focus"); };
  const close = () => { addc.classList.remove("typing"); inp.value = ""; lab.textContent = "+ " + label; };
  addc.onclick = open;
  addc.onkeydown = (e) => { if (e.target === addc && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); open(); } };
  inp.onkeydown = (e) => {
    if (e.key === "Enter" && inp.value.trim()) { e.preventDefault(); const v = inp.value.trim(); close(); onAdd(v); }
    if (e.key === "Escape") close();
  };
  inp.onblur = () => setTimeout(() => { if (!inp.value.trim()) close(); }, 120);
}

// ---------- Sleep dial: 12 hours, AM/PM on each time ----------
function dialHtml() {
  return `<div class="dialw"><div class="dial"><svg id="dial" viewBox="0 0 300 300" aria-label="Sleep window"></svg><div class="mid"><b class="disp" id="slp"></b><span>sleep</span></div></div></div>
  <div class="tiles" style="max-width:440px;margin:18px auto 0"><div class="tile" style="background:var(--plan)"><small>Bedtime</small><b class="disp" id="bedT"></b><div class="ampm" data-k="sleep"><button>AM</button><button>PM</button></div></div><div class="tile" style="background:var(--fun)"><small>Wake up</small><b class="disp" id="wakeT"></b><div class="ampm" data-k="wake"><button>AM</button><button>PM</button></div></div></div>`;
}
function wireDial(st, onChange) {
  const svg = $("dial"), C = 150, R = 118;
  const ang = (m) => ((m % 720) / 720) * 2 * Math.PI - Math.PI / 2;
  const pt = (m, r = R) => [C + r * Math.cos(ang(m)), C + r * Math.sin(ang(m))];
  let tk = "";
  for (let i = 0; i < 24; i++) { const a = (i / 24) * 2 * Math.PI - Math.PI / 2, hr = i % 2 === 0, r1 = hr ? 90 : 95; tk += `<line x1="${C + r1 * Math.cos(a)}" y1="${C + r1 * Math.sin(a)}" x2="${C + 100 * Math.cos(a)}" y2="${C + 100 * Math.sin(a)}" stroke="var(--mute)" stroke-width="${hr ? 2.2 : 1.2}" stroke-linecap="round"/>`; }
  const nums = Array.from({ length: 12 }, (_, i) => { const h = i || 12, a = (i / 12) * 2 * Math.PI - Math.PI / 2; return `<text x="${C + 74 * Math.cos(a)}" y="${C + 74 * Math.sin(a) + 5}" text-anchor="middle" font-size="${i % 3 ? 13 : 16}" font-weight="${i % 3 ? 400 : 600}" fill="var(--${i % 3 ? "mute" : "sec"})">${h}</text>`; }).join("");
  const sun = '<circle r="4.5" fill="var(--card)"/>' + [0, 1, 2, 3, 4, 5, 6, 7].map((i) => { const a = (i * Math.PI) / 4; return `<line x1="${7.5 * Math.cos(a)}" y1="${7.5 * Math.sin(a)}" x2="${10 * Math.cos(a)}" y2="${10 * Math.sin(a)}" stroke="var(--card)" stroke-width="2" stroke-linecap="round"/>`; }).join("");
  svg.innerHTML = `<circle cx="150" cy="150" r="118" fill="none" stroke="var(--raise)" stroke-width="28"/><path id="arc" fill="none" stroke="var(--plan)" stroke-width="28" stroke-linecap="round"/>${tk}${nums}
    <g class="hd" id="hBed" tabindex="0" data-h="sleep" role="slider" aria-label="Bedtime"><circle class="k" r="19" fill="var(--ink)"/><path d="M4 -7a8 8 0 1 0 4 12a6.5 6.5 0 1 1 -4 -12z" fill="var(--card)"/></g>
    <g class="hd" id="hWake" tabindex="0" data-h="wake" role="slider" aria-label="Wake up"><circle class="k" r="19" fill="var(--ink)"/>${sun}</g>`;
  let drag = null, lastTxt = "", raf = 0, pend = null;
  const sl = $("slp");
  const ampm = [...document.querySelectorAll(".ampm")];
  const draw = () => {
    const span = (((st.wake - st.sleep) % 1440) + 1440) % 1440, face = (((st.wake % 720) - (st.sleep % 720)) % 720 + 720) % 720;
    const [x1, y1] = pt(st.sleep), [x2, y2] = pt(st.wake);
    $("arc").setAttribute("d", face < 1 ? "" : `M${x1} ${y1} A118 118 0 ${face > 360 ? 1 : 0} 1 ${x2} ${y2}`);
    $("hBed").setAttribute("transform", `translate(${x1} ${y1})`); $("hWake").setAttribute("transform", `translate(${x2} ${y2})`);
    const txt = Math.floor(span / 60) + "H" + (span % 60 ? " " + String(span % 60).padStart(2, "0") + "M" : "");
    if (txt !== lastTxt) { lastTxt = txt; sl.textContent = txt; sl.style.fontSize = ""; const maxW = svg.clientWidth * 0.36; if (sl.scrollWidth > maxW) sl.style.fontSize = Math.max(22, (44 * maxW) / sl.scrollWidth) + "px"; }
    $("bedT").textContent = h12(st.sleep).replace(/ [AP]M/, ""); $("wakeT").textContent = h12(st.wake).replace(/ [AP]M/, "");
    ampm.forEach((g) => { const pm = st[g.dataset.k] >= 720; g.children[0].classList.toggle("on", !pm); g.children[1].classList.toggle("on", pm); });
  };
  ampm.forEach((g) => [...g.children].forEach((b, i) => (b.onclick = () => { const k = g.dataset.k, pm = st[k] >= 720; if (pm !== !!i) { st[k] = (st[k] + 720) % 1440; draw(); snd("snap"); onChange && onChange(); } })));
  svg.addEventListener("pointerdown", (e) => { const h = e.target.closest(".hd"); if (!h) return; drag = h.dataset.h; h.classList.add("grab"); svg.setPointerCapture(e.pointerId); snd("grab"); });
  svg.addEventListener("pointermove", (e) => {
    if (!drag) return; pend = e;
    if (!raf) raf = requestAnimationFrame(() => {
      raf = 0; const r = svg.getBoundingClientRect(), x = ((pend.clientX - r.left) / r.width) * 300 - C, y = ((pend.clientY - r.top) / r.height) * 300 - C;
      let a = Math.atan2(y, x) + Math.PI / 2; if (a < 0) a += 2 * Math.PI;
      const pos = (Math.round((a / (2 * Math.PI)) * 144) % 144) * 5, old = st[drag], oldPos = old % 720;
      let half = old >= 720 ? 1 : 0;
      if (Math.abs(pos - oldPos) > 360) half ^= 1; // crossed 12 o'clock: AM and PM swap
      const m = half * 720 + pos;
      if (m !== old) { if (Math.floor(m / 60) !== Math.floor(old / 60)) snd("detent"); st[drag] = m; draw(); }
    });
  });
  const end = () => { if (!drag) return; svg.querySelectorAll(".hd").forEach((h) => h.classList.remove("grab")); drag = null; snd("settle"); onChange && onChange(); };
  svg.addEventListener("pointerup", end); svg.addEventListener("pointercancel", end);
  svg.addEventListener("keydown", (e) => { const h = e.target.closest(".hd"); if (!h) return; const d = e.key === "ArrowRight" || e.key === "ArrowUp" ? 15 : e.key === "ArrowLeft" || e.key === "ArrowDown" ? -15 : 0; if (!d) return; e.preventDefault(); st[h.dataset.h] = (st[h.dataset.h] + d + 1440) % 1440; draw(); snd("detent"); onChange && onChange(); });
  draw();
}

// ---------- Onboarding ----------
const ob = { step: 0, areas: ["Studies"], subs: {}, apps: ["Browser", "YouTube", "PDF reader"], times: { sleep: 23 * 60, wake: 7 * 60 }, focus: [25], drift: [90], breathe: true, customAreas: [], lists: {}, apps_list: [...APPS] };
const AREA_LIST = Object.keys(AREAS);
function steps() {
  return ["areas", ...ob.areas.map((a) => "sub:" + a), "apps", "focus", "drift", "breathe", "sleep", "look", "browser", "quiet"];
}
function onboarding(dir = 0) {
  const st = steps(), i = Math.min(ob.step, st.length - 1), k = st[i], last = i === st.length - 1;
  let body = "";
  if (k === "areas") body = `<h2 class="disp">What do you want to spend your days on?</h2>${pickChips(AREA_LIST.concat(ob.customAreas), ob.areas, { onChange: () => { for (const a of ob.areas) if (!AREA_LIST.includes(a) && !ob.customAreas.includes(a)) ob.customAreas.push(a); } })}`;
  else if (k.startsWith("sub:")) {
    const a = k.slice(4);
    ob.subs[a] = ob.subs[a] || [];
    ob.lists[a] = ob.lists[a] || [...(AREAS[a] || [])];
    body = `<h2 class="disp">${esc(a)}: which parts?</h2>${pickChips(ob.lists[a], ob.subs[a])}`;
  } else if (k === "apps") body = `<h2 class="disp">Where do you usually work?</h2>${pickChips(ob.apps_list, ob.apps)}`;
  else if (k === "focus") body = `<h2 class="disp">How long can you focus in one go?</h2>${focusChips("ofocus", ob.focus)}`;
  else if (k === "drift") body = `<h2 class="disp">How long before Bobbin steps in when you drift?</h2>${focusChips("odrift", ob.drift, DRIFT)}`;
  else if (k === "breathe") body = `<h2 class="disp">Take a breath before you switch?</h2>${breathHtml("obr")}`;
  else if (k === "sleep") body = `<h2 class="disp">When do you usually sleep?</h2>${dialHtml()}`;
  else if (k === "look") body = `<h2 class="disp">Look and sound</h2><div class="optrow"><div class="seg" id="otheme"><i></i><button data-v="dark">Dark</button><button data-v="light">Light</button><button data-v="daylight">Daylight</button></div><div class="seg" id="osound"><i></i><button>Sound on</button><button>Sound off</button></div></div>`;
  else if (k === "browser") body = `<h2 class="disp">Connect your browser</h2><div class="optrow"><span style="color:var(--sec);font-size:17px">Open the Bobbin extension and type this code.</span>${codeBtn("ocode")}${statusHtml()}</div>`;
  else body = `<h2 class="disp">Two quiet days first</h2><p style="font-size:18px;color:var(--sec);margin:0">No nudges while Bobbin learns your rhythm.</p>`;
  app.innerHTML = titlebar() + `<main class="ob"><div><img class="obbob" src="${bobby}" alt="" draggable="false" data-tauri-drag-region><div class="brand wm" data-tauri-drag-region>bobbin</div><div class="steps"><i style="width:${((i + 1) / st.length) * 100}%"></i></div></div>
    <section class="obbody${dir ? " in" : ""}">${body}</section>
    <footer class="obfoot">${i ? pb("Back", { icon: "left", tone: "ghost", left: true, id: "back" }) : "<span></span>"}
      <div class="row">${last ? pb("Skip, nudge me now", { tone: "ghost", icon: "", id: "skipq" }) + pb("Start quiet days", { id: "next" }) : pb("Continue", { id: "next" })}</div></footer></main>`;
  wireTitlebar();
  if (dir) requestAnimationFrame(() => reveal(app.querySelector(".obbody")));
  if (k === "sleep") wireDial(ob.times);
  if (k === "look") {
    seg($("otheme"), Math.max(0, THEMES.indexOf(savedTheme())), (_, b) => setTheme(b.dataset.v));
    seg($("osound"), soundOn ? 0 : 1, (j) => { setSound(j === 0); if (j === 0) snd("chime"); });
  }
  if (k === "browser") wireCode("ocode");
  if (k === "breathe") seg($("obr"), ob.breathe ? 0 : 1, (j) => { ob.breathe = j === 0; if (j === 0) breathDemo(); });
  const finish = async (skip) => {
    const subs = Object.entries(ob.subs).filter(([a]) => ob.areas.includes(a)).flatMap(([a, l]) => l.map((s) => a + "|" + s));
    await call("onboard", { areas: ob.areas, subs, apps: ob.apps, sleep: ob.times.sleep, wake: ob.times.wake, skipQuiet: skip });
    snd("chime");
    await call("configure", { values: { attention: ob.focus[0], max_drift: ob.drift[0], breathe: ob.breathe } });
    shown = "";
    refresh();
  };
  $("next").onclick = () => {
    if (k === "areas" && !ob.areas.length) { $("next").animate([{ transform: "translateX(-4px)" }, { transform: "translateX(4px)" }, { transform: "none" }], 200); snd("soft"); return; }
    snd("snap");
    if (last) finish(false); else { ob.step = i + 1; onboarding(1); }
  };
  if ($("back")) $("back").onclick = () => { snd("tap"); ob.step = i - 1; onboarding(-1); };
  if ($("skipq")) $("skipq").onclick = () => { snd("snap"); finish(true); };
}
/** Single-choice chips for a time, with "Other" for a custom value in minutes. */
function focusChips(id, sel, list = FOCUS) {
  const isDrift = list === DRIFT;
  const fmt = (v) => (isDrift ? (v < 60 ? v + " sec" : v % 60 ? `${Math.floor(v / 60)} min ${v % 60} sec` : v / 60 + " min") : v + " min");
  setTimeout(() => {
    const host = $(id);
    if (!host) return;
    const wire = (b) => (b.onclick = () => { sel[0] = +b.dataset.v; host.querySelectorAll(".chip[data-v]").forEach((x) => x.classList.toggle("on", x === b)); b.classList.remove("pop"); void b.offsetWidth; b.classList.add("pop"); snd("tap"); host.dispatchEvent(new Event("change")); });
    host.querySelectorAll(".chip[data-v]").forEach(wire);
    typingChip(host.querySelector(".chip.add"), (v) => {
      const n = parseFloat(v); if (!(n > 0)) return;
      const val = Math.round(isDrift ? n * 60 : n);
      const b = document.createElement("button"); b.className = "chip"; b.dataset.v = val; b.textContent = fmt(val);
      host.querySelector(".chip.add").before(b); wire(b); b.click();
    }, "Other");
  });
  const vals = list.map((x) => x[0]);
  const extra = vals.includes(sel[0]) ? [] : [[sel[0], fmt(sel[0])]];
  return `<div class="chips" id="${id}">${[...list, ...extra].map(([v, l]) => `<button class="chip${v === sel[0] ? " on" : ""}" data-v="${v}">${l}</button>`).join("")}<div class="chip add" role="button" tabindex="0"><span>+ Other</span><input aria-label="Minutes" maxlength="6" placeholder="minutes"></div></div>`;
}

// A 5-second breath between choosing a material and switching to it.
function breathHtml(id, demo = true) {
  return `<div class="optrow"><div class="seg" id="${id}"><i></i><button>Breathe for 5 sec</button><button>Switch right away</button></div>${demo ? '<div class="bdemo" aria-hidden="true"><i></i></div>' : ""}</div>`;
}
function breathDemo() {
  const d = document.querySelector(".bdemo i");
  if (!d) return;
  d.classList.remove("go"); void d.offsetWidth; d.classList.add("go");
}

// ---------- Settings, warning dialog, toast ----------
const veil = document.createElement("div"); veil.className = "veil"; document.body.appendChild(veil);
const panel = document.createElement("aside"); panel.className = "panel"; document.body.appendChild(panel);
const dlg = document.createElement("div"); dlg.className = "dlg"; dlg.setAttribute("role", "dialog"); document.body.appendChild(dlg);
const toast = document.createElement("div"); toast.className = "toast"; document.body.appendChild(toast);
function showToast(t) { toast.textContent = t; toast.classList.add("show"); clearTimeout(toast._t); toast._t = setTimeout(() => toast.classList.remove("show"), 2400); }
const closeAll = () => { veil.classList.remove("show"); panel.classList.remove("show"); dlg.classList.remove("show"); };
veil.onclick = () => { closeAll(); snd("close"); };
addEventListener("keydown", (e) => { if (e.key === "Escape" && veil.classList.contains("show")) { closeAll(); snd("close"); } });

function openSettings() {
  const p = S.profile, areas = Object.keys(S.stats.area_xp || {}).filter((n) => !["Fun", "Rest", "Life"].includes(n));
  const focus = [Math.round(p.attention)], drift = [p.max_drift_said || 90];
  const times = { sleep: p.sleep, wake: p.wake };
  const md = p.max_drift || 90;
  panel.innerHTML = `<div class="ph"><h3 class="disp">Settings</h3><button class="ib" id="pclose" aria-label="Close">${ICON.x}</button></div>
    <div class="sect"><small>Look</small><div class="row"><div class="seg" id="stheme"><i></i><button data-v="dark">Dark</button><button data-v="light">Light</button><button data-v="daylight">Daylight</button></div><div class="seg" id="ssound"><i></i><button>Sound on</button><button>Sound off</button></div></div></div>
    <div class="sect"><small>Browser</small><div class="row" style="gap:14px">${codeBtn("scode")}${statusHtml()}</div></div>
    <div class="sect"><small>When you switch back</small>${breathHtml("sbr", false)}</div>
    <div class="sect"><small>The tab or app you drifted into</small><div class="optrow"><div class="seg" id="sclose"><i></i><button>Close it</button><button>Minimise it</button></div></div><div class="learn">Apps still ask to save first.</div></div>
    <div class="sect"><small>Focus span</small>${focusChips("sfocus", focus)}<div class="learn">Learned so far: about ${Math.round(p.attention)} min.</div></div>
    <div class="sect"><small>Step in after drifting for</small>${focusChips("sdrift", drift, DRIFT)}<div class="learn">Learned so far: ${md < 60 ? md + " sec" : Math.floor(md / 60) + " min" + (md % 60 ? " " + (md % 60) + " sec" : "")}.</div></div>
    <div class="sect"><small>Sleep</small>${dialHtml()}</div>
    ${areas.length ? `<div class="sect"><small>Short names</small>${areas.map((a) => `<label class="short"><span>${esc(a)}</span><input data-a="${esc(a)}" value="${esc(S.settings.shorts?.[a] || "")}" placeholder="${esc(shortName(a))}" maxlength="10"></label>`).join("")}</div>` : ""}
    <div class="sect"><small>Bobbin</small><div class="row" style="justify-content:space-between"><span id="sver">Version</span>${pb("Check for updates", { tone: "plan", icon: "right", id: "supd", cls: "sm" })}</div></div>
    <div class="sect" style="border:0"><div class="row">${pb("Pause for an hour", { tone: "fun", icon: "play", id: "spause", cls: "sm" })}</div></div>`;
  call("app_version").then((v) => { if ($("sver")) $("sver").textContent = "Version " + String(v).replace(/\.0$/, ""); });
  $("supd").onclick = async () => {
    const b = $("supd"); b.querySelector(".lb").textContent = "Checking"; snd("tap");
    try { const r = await call("check_update"); if (!r.version) showToast("You have the newest Bobbin"); } catch { showToast("Couldn't check for updates"); }
    b.querySelector(".lb").textContent = "Check for updates";
  };
  seg($("stheme"), Math.max(0, THEMES.indexOf(savedTheme())), (_, b) => setTheme(b.dataset.v));
  seg($("ssound"), soundOn ? 0 : 1, (j) => { setSound(j === 0); if (j === 0) snd("chime"); });
  wireCode("scode");
  seg($("sclose"), S.settings.keep_drift ? 1 : 0, (j) => call("configure", { values: { close_drift: j === 0 } }).then(refresh));
  seg($("sbr"), S.settings.skip_breath ? 1 : 0, (j) => { call("configure", { values: { breathe: j === 0 } }).then(refresh); if (j === 0) breathDemo(); });
  wireDial(times, () => call("configure", { values: { sleep: times.sleep, wake: times.wake } }));
  setTimeout(() => {
    $("sfocus").addEventListener("change", () => call("configure", { values: { attention: focus[0] } }));
    $("sdrift").addEventListener("change", () => call("configure", { values: { max_drift: drift[0] } }));
  });
  panel.querySelectorAll(".short input").forEach((i) => (i.onchange = () => call("configure", { values: { shorts: { [i.dataset.a]: i.value } } }).then(refresh)));
  $("pclose").onclick = () => { closeAll(); snd("close"); };
  $("spause").onclick = async () => { await call("pause", { minutes: 60 }); showToast("Paused for an hour"); closeAll(); };
  veil.classList.add("show"); panel.classList.add("show"); snd("open"); reveal(panel, { max: 500 });
}

function confirmEnd() {
  dlg.innerHTML = `<h3 class="disp">End the day?</h3><p>Tracking stops until tomorrow.</p><div class="row">${pb("Cancel", { tone: "ghost", icon: "", id: "dno" })}<button class="pb red" id="dyes">End day</button></div>`;
  veil.classList.add("show"); dlg.classList.add("show"); snd("open"); reveal(dlg, { max: 300 });
  $("dno").onclick = () => { closeAll(); snd("close"); };
  $("dyes").onclick = async () => { closeAll(); snd("trash"); await call("end_day"); shown = ""; refresh(); };
}

// ---------- Morning ----------
function chipGroups() {
  const subs = S.settings.subs || [];
  const by = {};
  for (const s of subs) { const [a, n] = s.includes("|") ? s.split("|") : [S.settings.areas?.[0] || "Studies", s]; (by[a] = by[a] || []).push(n); }
  for (const a of S.settings.areas || []) if (!by[a]) by[a] = (AREAS[a] || []).slice(0, 6);
  const groups = Object.entries(by).filter(([, l]) => l.length).map(([a, l]) => [a, l.map((n) => [n, "deep", 50, a])]);
  if (!groups.length) groups.push(["Studies", AREAS.Studies.slice(0, 6).map((n) => [n, "deep", 50, "Studies"])]);
  return [
    ...groups,
    ["Small tasks", [["Reply to messages", "small", 25, "Life"], ["Email", "small", 25, "Work"], ["Errands", "small", 25, "Life"], ["Calls", "small", 25, "Life"], ["Tidy up", "small", 25, "Life"]]],
    ["Planned fun", [["Social media", "fun", 25, "Fun"], ["YouTube", "fun", 25, "Fun"], ["Games", "fun", 50, "Fun"], ["A show", "fun", 50, "Fun"], ["Friends", "fun", 50, "Fun"]]],
    ["Anchors", [["Lunch", "anchor", 30, "Life"], ["Dinner", "anchor", 30, "Life"], ["Gym", "anchor", 50, "Health"], ["Prayer", "anchor", 15, "Life"], ["Walk", "anchor", 25, "Health"], ["Commute", "anchor", 45, "Life"]]],
    ["Rest", [["Nap", "rest", 25, "Rest"], ["Nothing, on purpose", "rest", 25, "Rest"], ["Stretch", "rest", 15, "Rest"]]],
  ];
}
function chipsHtml() {
  return chipGroups().map(([g, items], gi) => `<details class="grp"${gi === 0 ? " open" : ""}><summary>${esc(g)}<span>${items.length}</span></summary><div class="chips">${items.map(([n, k, m, a]) => `<button class="chip" data-add="${esc(n)}" data-kind="${k}" data-mins="${m}" data-area="${esc(a)}">${esc(n)}</button>`).join("")}<div class="chip add" role="button" tabindex="0" data-kind="${items[0][1]}" data-area="${esc(items[0][3])}"><span>+ Your own</span><input aria-label="New task" maxlength="40"></div></div></details>`).join("");
}
function wireChips(host, after) {
  host.querySelectorAll("[data-add]").forEach((b) => b.onclick = async () => {
    b.classList.remove("pop"); void b.offsetWidth; b.classList.add("pop");
    snd("add");
    await call("add_task", { title: b.dataset.add, kind: b.dataset.kind, mins: +b.dataset.mins, area: b.dataset.area }); after && after();
  });
  host.querySelectorAll(".chip.add").forEach((addc) => typingChip(addc, async (v) => {
    const kind = addc.dataset.kind || "deep";
    snd("add");
    await call("add_task", { title: v, kind, mins: kind === "deep" ? 50 : 25, area: addc.dataset.area || "Life" }); after && after();
  }, "Your own"));
}
let wi = 0;
function morning() {
  const tasks = S.tasks;
  const keepY = shown === "morning" ? app.scrollTop : 0;
  const openGroups = [...app.querySelectorAll("details.grp")].map((d) => d.open);
  app.innerHTML = titlebar() + `<main class="flow plan"><h2 class="disp">Plan today</h2>
    <div id="plist">${tasks.length ? tasks.map((t) => `<div class="ti"><span class="dot" style="--c:${color(t)};border-color:${color(t)}"></span><span class="nm">${esc(t.title)}</span>${t.kind === "anchor" || t.kind === "rest" ? "" : `<button class="tc" data-len="${t.id}">${t.mins} min</button>`}<button class="mainb${t.main ? " on" : ""}" data-main="${t.id}">Main</button><button class="x" data-rm="${t.id}" aria-label="Remove">×</button></div>`).join("") : '<p class="empty">Tap tasks in from below.</p>'}</div>
    <div class="seg c energy" id="energy"><i></i><button data-c="var(--fun)" data-v="low">Low energy</button><button data-c="var(--plan)" data-v="ok">OK</button><button data-c="var(--coral)" data-v="high">High</button></div>
    <div class="two">${pb("Same as yesterday", { tone: "ghost", icon: "", id: "same" })}${pb("Free day", { tone: "ghost", icon: "", id: "free" })}</div>
    ${tasks.length ? `<div class="lbl">Start with</div><div class="wwrap"><div class="wband"></div><div class="wheel" id="wheel"><div class="pad"></div>${tasks.map((t) => `<div>${esc(t.title)}</div>`).join("")}<div class="pad"></div></div></div>
    <div style="margin-top:14px">${pb("Start " + esc(tasks[0].title), { id: "go", cls: "wide" })}</div>` : ""}
    <div class="lbl">Add to today</div>${chipsHtml()}</main>`;
  if (openGroups.length) app.querySelectorAll("details.grp").forEach((d, i) => { if (i < openGroups.length) d.open = openGroups[i]; });
  app.scrollTop = keepY;
  wireTitlebar();
  wireChips(app, refresh);
  app.querySelectorAll("[data-rm]").forEach((b) => b.onclick = async () => { snd("soft"); await call("remove_task", { id: b.dataset.rm }); refresh(); });
  app.querySelectorAll("[data-main]").forEach((b) => b.onclick = async () => { snd("snap"); await call("set_main", { id: b.dataset.main }); refresh(); });
  app.querySelectorAll("[data-len]").forEach((b) => b.onclick = async () => { const t = tasks.find((x) => x.id === b.dataset.len); snd("tap"); await call("set_mins", { id: t.id, mins: t.mins === 25 ? 50 : t.mins === 50 ? 90 : 25 }); refresh(); });
  const lv = ["low", "ok", "high"].indexOf(S.energy);
  seg($("energy"), lv < 0 ? 1 : lv, (i, b) => call("set_energy", { energy: b.dataset.v }));
  $("free").onclick = async () => { snd("open"); await call("free_day"); refresh(); };
  $("same").onclick = async () => { snd("add"); await call("same_as_yesterday"); refresh(); };
  if (!tasks.length) return;
  const wh = $("wheel"), items = [...wh.children].slice(1, -1), lab = $("go").querySelector(".lb");
  wi = Math.min(wi, tasks.length - 1);
  let wraf = 0, cur = -1;
  const paint = () => {
    wraf = 0; const c = wh.scrollTop + wh.clientHeight / 2;
    items.forEach((el) => { const d = (el.offsetTop + 28 - c) / 56, ad = Math.min(Math.abs(d), 2.2); el.style.transform = `perspective(420px) rotateX(${-d * 24}deg) scale(${1 - ad * 0.07})`; el.style.opacity = 1 - ad * 0.33; });
    const i = Math.max(0, Math.min(tasks.length - 1, Math.round(wh.scrollTop / 56)));
    if (i !== cur) { if (cur >= 0) { snd("notch"); try { navigator.vibrate?.(6); } catch {} } items.forEach((el, k) => { el.classList.toggle("sel", k === i); el.classList.remove("land"); }); void items[i].offsetWidth; items[i].classList.add("land"); cur = i; wi = i; lab.textContent = "Start " + tasks[i].title; }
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
  app.innerHTML = titlebar() + (S.quiet_days ? `<div class="banner"><span>Quiet days, no nudges until ${S.quiet_until ? new Date(S.quiet_until * 60000).toLocaleDateString(undefined, { weekday: "long" }) : "the day after tomorrow"}.</span>${pb("Start nudges now", { tone: "ghost", cls: "sm", id: "endq" })}</div>` : "") +
  `<main class="dash${S.quiet_days ? " withbanner" : ""}"><div class="col l">
    <section class="card" id="xpcard"><div class="xp"><div class="lv"><small>Level</small><div class="lvn disp"><span id="lvn"></span></div></div>
      <div><div class="xpb"><i id="xpb"></i></div><div class="row" style="justify-content:space-between"><span class="disp" style="font-size:20px" id="xpt"></span></div></div></div>
      <div class="areas" id="areas"></div><div class="learned" id="learned"></div><span class="gain disp" id="gain"></span></section>
    <section class="card" id="daycard"><div class="dl-top"><div class="row" style="gap:14px"><h2 class="disp">Today</h2><div class="seg" id="view"><i></i><button>Now</button><button>Whole day</button></div></div><span class="disp big" id="onplan"></span></div>
      <div class="lanes" id="lanes"><i class="arrow" id="arrow"></i><div class="lane" id="plan"></div></div>
      <div class="axis" id="axis"></div>
      <div class="snake"><svg id="snake" aria-label="What you did, in four rows"></svg></div>
      <div class="key"><span><i style="background:var(--plan)"></i>On plan</span><span><i style="background:var(--drift)"></i>Drift</span><span><i style="background:var(--fun)"></i>Fun, rest</span><span><i style="background:var(--ink)"></i>Came back</span></div>
      <div class="dstats"><div><small>Focused</small><b class="disp" id="stF"></b></div><div><small>Drift</small><b class="disp" id="stD" style="color:var(--drift)"></b></div><div><small>Came back</small><b class="disp" id="stC"></b></div><div><small>Next up</small><b class="disp" id="stN" style="font-size:22px;margin-top:10px"></b></div></div></section>
  </div><div class="col r">
    <section class="card" id="taskcard"><div class="row" style="justify-content:space-between"><h2 class="disp">Tasks</h2><span class="disp" style="font-size:20px;color:var(--sec)" id="taskcount"></span></div>
      <div id="tasklist"></div><button class="addt" id="addt">+ Add task</button><div class="scrim" id="scrim"></div>
      <div class="sheet"><div class="grab"></div><h3 class="disp">Add to today</h3>${chipsHtml()}</div></section>
    <section class="card" id="matcard"><div class="row" style="justify-content:space-between"><h2 class="disp">Add material</h2><div class="tpick"><button class="btn sm" id="qtask" aria-haspopup="menu" aria-label="Task"><span></span><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg></button><div class="tmenu" id="tmenu" role="menu"></div></div></div>
      <div class="mrow"><div class="seg" id="mmode"><i></i><button>Search</button><button>Apps</button><button>Link</button></div><button class="addedT" id="addedT" aria-expanded="false" hidden><span></span><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg></button></div>
      <div class="added" id="added"></div>
      <input class="srch" id="q" placeholder="Search or paste a link" aria-label="Search">
      <div class="res" id="res"><div id="rows"></div><div class="fade"></div></div>
      <div class="more"><button id="moreBtn" aria-label="Show more results"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg></button></div></section>
  </div></main>`;
  wireTitlebar();
  if ($("endq")) $("endq").onclick = async () => { await call("end_quiet"); shown = ""; refresh(); };
  seg($("view"), view === "day" ? 1 : 0, (i) => { view = i ? "day" : "now"; drawDay(); });
  new ResizeObserver(() => drawSnake()).observe($("snake"));
  const card = $("taskcard");
  $("addt").onclick = () => { card.classList.add("open"); snd("open"); };
  $("scrim").onclick = () => { card.classList.remove("open"); snd("close"); };
  wireChips(card.querySelector(".sheet"), () => { card.classList.remove("open"); refresh(); });
  let timer = 0, open = false;
  const res = $("res"), CLOSED = 56 * 2 + 38, OPEN_MAX = 56 * 7;
  res.style.height = CLOSED + "px";
  $("q").addEventListener("focus", () => snd("focus"));
  $("q").addEventListener("input", () => { clearTimeout(timer); timer = setTimeout(search, 160); });
  $("moreBtn").onclick = () => { open = !open; res.classList.toggle("open", open); res.style.height = (open ? Math.min($("rows").scrollHeight, OPEN_MAX) : CLOSED) + "px"; snd(open ? "open" : "close"); };
  $("qtask").onclick = (e) => { e.stopPropagation(); const m = $("tmenu"); const open = !m.classList.contains("show"); if (open) renderTaskMenu(); m.classList.toggle("show", open); snd(open ? "open" : "close"); };
  document.addEventListener("click", (e) => { const m = $("tmenu"); if (m && !e.target.closest(".tpick")) m.classList.remove("show"); });
  const MODES = ["search", "apps", "link"], PH = ["Search or paste a link", "Find an app", "Paste a link"];
  seg($("mmode"), MODES.indexOf(mmode), (i) => { mmode = MODES[i]; open = false; res.classList.remove("open"); res.style.height = CLOSED + "px"; res.scrollTop = 0; $("q").placeholder = PH[i]; $("q").value = ""; search(); if (i === 2) $("q").focus(); });
  $("q").addEventListener("keydown", (e) => { if (e.key === "Enter" && mmode === "link") $("rows").querySelector("[data-i]")?.click(); });
  if (window.BOBBIN_DEMO && !$("q").value) $("q").value = "Biology one shot CQ";
  search();
  update();
}

let mmode = "search";
function renderTaskMenu() {
  const m = $("tmenu");
  const list = [...S.tasks].sort((a, b) => a.done - b.done);
  m.innerHTML = list.map((t) => `<button role="menuitem" data-id="${t.id}" class="${t.id === qtask ? "on" : ""}${t.done ? " dn" : ""}"><i style="background:${color(t)}"></i><span>${esc(t.title)}</span>${t.id === S.current && !t.done ? "<em>Now</em>" : ""}<small>${(t.resources || []).length || ""}</small></button>`).join("") || "<p>Add a task first</p>";
  m.querySelectorAll("button").forEach((b) => b.onclick = () => { qtask = b.dataset.id; m.classList.remove("show"); addedOpen = false; snd("tap"); setTaskLabel(); renderAdded(); });
}
function setTaskLabel() {
  const t = S.tasks.find((x) => x.id === qtask);
  const l = $("qtask")?.querySelector("span");
  if (l) l.textContent = t ? t.title : "Add a task first";
}
async function search() {
  const apps = mmode === "apps";
  let list = await call(apps ? "app_list" : "search", { q: $("q")?.value || "" });
  const rows = $("rows");
  if (!rows) return;
  if (mmode === "link") {
    // Just links: what you pasted, or a link already on the clipboard.
    list = list.filter((r) => r.kind === "Link" || r.kind === "Clipboard");
    if (!list.length) { rows.innerHTML = `<div class="qr"><span class="k">Link</span><span class="n">Paste a full link<small>Any page, video, PDF or doc that starts with https://</small></span></div>`; return; }
  }
  if (apps) {
    const have = new Set(((S.tasks.find((t) => t.id === qtask) || {}).resources || []).filter((r) => r.type === "app").map((r) => r.exe));
    rows.innerHTML = `<div class="qr"><span class="k">Other</span><span class="n">Any other app<small>Pick it from your PC</small></span>${pb("Browse", { tone: "plan", icon: "search", cls: "sm", id: "browse" })}</div>` +
      list.map((r, i) => `${i === 0 || list[i - 1].group !== r.group ? `<div class="qh">${esc(r.group)}</div>` : ""}<div class="qr"><span class="k">${esc(r.kind)}</span><span class="n">${esc(r.name)}${r.detail ? `<small>${esc(r.detail)}</small>` : ""}</span>${pb(have.has(r.resource.exe) ? "Added" : "Add", { tone: "plan", icon: "plus", cls: "sm" + (have.has(r.resource.exe) ? " done" : ""), attrs: `data-i="${i}"` })}</div>`).join("");
    $("browse").onclick = async (e) => {
      if (!qtask) { showToast("Add a task first"); return; }
      const b = e.currentTarget; snd("open");
      const r = await call("browse_app");
      if (!r) return;
      const ns = await call("attach", { id: qtask, resource: r }); if (ns?.tasks) S = ns;
      burst(b); snd("add"); showToast(`Added ${r.title}. It stays with this task.`); renderAdded();
    };
    rows.querySelectorAll("[data-i]").forEach((b) => b.onclick = async () => {
      if (!qtask) { showToast("Add a task first"); return; }
      if (b.classList.contains("done")) return;
      const ns = await call("attach", { id: qtask, resource: list[+b.dataset.i].resource }); if (ns?.tasks) S = ns;
      b.querySelector(".lb").textContent = "Added"; b.classList.add("done"); burst(b); snd("add"); renderAdded();
    });
    return;
  }
  rows.innerHTML = list.map((r, i) => `<div class="qr"><span class="k">${esc(r.kind)}</span><span class="n">${esc(r.name)}<small>${esc(r.detail)}</small></span>${pb(r.pick ? "Pick" : "Add", { tone: "plan", icon: r.pick ? "search" : "plus", cls: "sm", attrs: `data-i="${i}"` })}</div>`).join("");
  rows.querySelectorAll("[data-i]").forEach((b) => b.onclick = async () => {
    const r = list[+b.dataset.i];
    if (!qtask) { showToast("Add a task first"); return; }
    if (r.pick) {
      window.__pickAnchor = b; snd("open");
      const cr = b.closest(".card").getBoundingClientRect(), br = b.getBoundingClientRect();
      call("open_picker", { url: r.pick, task: qtask, x: cr.left, y: br.top + br.height / 2 }).catch(() => showToast("Couldn't open the search"));
      return;
    }
    if (b.classList.contains("done")) return;
    const ns = await call("attach", { id: qtask, resource: r.resource }); if (ns?.tasks) S = ns;
    b.querySelector(".lb").textContent = "Added"; b.classList.add("done"); burst(b); snd("add");
    renderAdded();
  });
}
on("picked", (m) => {
  const t = S?.tasks.find((x) => x.id === m.task);
  showToast(`Added to ${t ? t.title : "your task"}: ${m.title}`);
  const a = window.__pickAnchor;
  burst(a && document.contains(a) ? a : $("q")); snd("add");
  refresh();
});

// Update the dashboard in place so animations keep running.
function update() {
  updateTitlebar();
  const st = S.stats;
  const lvn = $("lvn");
  if (lvn.textContent && +lvn.textContent < st.level) { lvn.classList.remove("up"); void lvn.offsetWidth; lvn.classList.add("up"); burst(lvn); snd("done"); }
  lvn.textContent = st.level;
  $("xpb").style.width = (st.xp / 200) * 100 + "%";
  $("xpt").textContent = st.xp + " / 200 XP";
  const xp = { ...Object.fromEntries((S.settings.areas || []).map((a) => [a, 0])), ...(st.area_xp || {}) };
  const areas = Object.entries(xp).filter(([n]) => !["Fun", "Rest", "Life"].includes(n)).sort((a, b) => b[1] - a[1]).slice(0, 6), mx = Math.max(1, ...areas.map((a) => a[1]));
  const cols = ["var(--plan)", "var(--coral)", "var(--fun)", "var(--plan)", "var(--coral)", "var(--fun)"];
  $("areas").innerHTML = areas.map(([n, v], i) => `<div class="ar" title="${esc(n)}"><small>${esc(shortName(n))}<b>${v}</b></small><div class="b"><i style="width:${(v / mx) * 100}%;background:${cols[i]}"></i></div></div>`).join("");
  $("learned").innerHTML = `<span>Focus span <b>${Math.round(S.profile.attention)} min</b></span><span>Sleep <b>about ${h12(S.profile.sleep)}</b></span>${S.paused ? "<span><b>Paused</b></span>" : ""}`;
  const list = $("tasklist");
  // One row per task id: any extra row (from a duplicate id) goes.
  const have = new Map();
  for (const el of [...list.children]) { if (have.has(el.dataset.id)) el.remove(); else have.set(el.dataset.id, el); }
  const work = S.tasks.filter(isWork);
  for (const t of S.tasks) {
    let el = have.get(t.id);
    if (!el) {
      el = document.createElement("div");
      el.className = "item" + (shownOnce ? " in" : "");
      el.dataset.id = t.id;
      el.innerHTML = `<div><div class="ti"><button class="dot" aria-label="Mark done">${VICTORY}</button><span class="nm"></span><em class="len"></em><button class="go">Open</button><button class="x" aria-label="Remove">×</button></div></div>`;
      el.querySelector(".dot").onclick = async (e) => { const btn = e.currentTarget, done = !el.querySelector(".ti").classList.contains("done"); el.querySelector(".ti").classList.toggle("done", done); if (done) { burst(btn); snd("done"); } else snd("soft"); const xp = await call("set_done", { id: t.id, done }); if (xp) gain(xp); refresh(); };
      el.querySelector(".go").onclick = async () => { snd("chime"); await call("start_task", { id: t.id }); refresh(); };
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
  if (!qtask || !S.tasks.find((t) => t.id === qtask)) qtask = (S.tasks.find((t) => t.id === S.current) || work.find((t) => !t.done) || S.tasks[0] || {}).id || null;
  setTaskLabel();
  if ($("tmenu")?.classList.contains("show")) renderTaskMenu();
  renderAdded();
  drawDay();
  shownOnce = true;
}

// What's already attached to the chosen task, with a way to take things off.
let addedOpen = false;
const KIND = { video: "Video", web: "Page", pdf: "PDF", app: "App" };
function matSub(r) {
  const mmss = (s) => { s = Math.max(0, Math.floor(s)); return (s >= 3600 ? Math.floor(s / 3600) + ":" + String(Math.floor(s / 60) % 60).padStart(2, "0") : Math.floor(s / 60)) + ":" + String(s % 60).padStart(2, "0"); };
  const host = (u) => { try { return new URL(u).hostname.replace(/^www\./, ""); } catch { return ""; } };
  if (r.type === "video") return r.pos >= 5 ? "At " + mmss(r.pos) + (r.dur > 0 ? " of " + mmss(r.dur) : "") : host(r.url);
  if (r.type === "web") return host(r.url);
  if (r.type === "pdf") return "Page " + r.page;
  return "Stays with this task";
}
function renderAdded() {
  const box = $("added"), tg = $("addedT");
  if (!box || !S) return;
  const t = S.tasks.find((x) => x.id === qtask), rs = t?.resources || [];
  tg.hidden = !rs.length;
  if (!rs.length) addedOpen = false;
  tg.querySelector("span").textContent = rs.length + " added";
  tg.setAttribute("aria-expanded", addedOpen);
  tg.classList.toggle("open", addedOpen);
  box.className = "added" + (addedOpen ? " open" : "");
  box.innerHTML = `<div class="list"><div>${rs.map((r, i) => `<div class="mat"><span class="k ${KIND[r.type]}">${KIND[r.type]}</span><span class="n"><span>${esc(r.title)}</span><small>${esc(matSub(r))}</small></span><button class="x" data-i="${i}" aria-label="Remove">×</button></div>`).join("")}</div></div>`;
  tg.onclick = () => { addedOpen = !addedOpen; box.classList.toggle("open", addedOpen); tg.classList.toggle("open", addedOpen); tg.setAttribute("aria-expanded", addedOpen); snd(addedOpen ? "open" : "close"); };
  box.querySelectorAll(".x").forEach((b) => b.onclick = async () => { snd("soft"); const ns = await call("remove_material", { task: qtask, i: +b.dataset.i }); if (ns?.tasks) S = ns; renderAdded(); search(); });
}
let shownOnce = false;
function gain(n) { const g = $("gain"); if (!g) return; g.textContent = "+" + n; g.classList.remove("go"); void g.offsetWidth; g.classList.add("go"); }

// Day line: epoch minutes mapped onto a window of the local day.
const segEls = [];
let win_ = [0, 1], snakeWin_ = [0, 1];
// What you actually did, as a thin line folded into four rows so slow progress is visible.
// It redraws every second from the real clock, so the tip keeps creeping forward between updates.
function drawSnake() {
  const svg = $("snake");
  if (!svg || !S) return;
  const W = svg.clientWidth, ROWS = 4, gap = 32, r = gap / 2, sw = 7, top = sw;
  if (W < 50) return;
  const H = top * 2 + gap * (ROWS - 1);
  svg.setAttribute("viewBox", `0 0 ${W} ${H}`);
  svg.style.height = H + "px";
  const nowF = Date.now() / 60000, x0 = r + sw + 40, x1 = W - r - sw - 40, a = snakeWin_[0], z = Math.max(snakeWin_[1], nowF + 30);
  const pos = (t) => { const f = Math.max(0, Math.min(1, (t - a) / (z - a))) * ROWS, k = Math.min(ROWS - 1, Math.floor(f)), g = f - k; return [k % 2 ? x1 - g * (x1 - x0) : x0 + g * (x1 - x0), top + k * gap, k]; };
  const rowT = (k) => a + ((z - a) * k) / ROWS;
  // The track: rows joined by half-circle turns.
  let track = `M${x0} ${top}`;
  for (let k = 0; k < ROWS; k++) {
    const y = top + k * gap, end = k % 2 ? x0 : x1;
    track += ` H${end}`;
    if (k < ROWS - 1) track += ` A${r} ${r} 0 0 ${k % 2 ? 0 : 1} ${end} ${y + gap}`;
  }
  const piece = (t0, t1, cls) => {
    let d = "";
    for (let k = 0; k < ROWS; k++) {
      const s0 = Math.max(t0, rowT(k)), s1 = Math.min(t1, rowT(k + 1));
      if (s1 <= s0) continue;
      const [ax, ay] = pos(s0 + 1e-6), [bx] = pos(s1 - 1e-6);
      d += `M${ax} ${ay} H${bx} `;
      if (t1 > rowT(k + 1) && k < ROWS - 1 && t0 < rowT(k + 1)) { const y = top + k * gap, ex = k % 2 ? x0 : x1; d += `M${ex} ${y} A${r} ${r} 0 0 ${k % 2 ? 0 : 1} ${ex} ${y + gap} `; }
    }
    return d ? `<path class="sk ${cls}" d="${d}"/>` : "";
  };
  const segs = S.segments.map((sg, i) => { const live = i === S.segments.length - 1 && sg.t1 >= S.now - 1; return piece(sg.t0, live ? Math.max(sg.t0 + 0.25, nowF) : sg.t1, sg.state); }).join("");
  const backs = (S.stats.came_back || []).map((t) => { const [x, y] = pos(t); return `<circle class="cb" cx="${x}" cy="${y}" r="4.5"/>`; }).join("");
  const [tx, ty] = pos(nowF);
  // A time at the start of each row: left for rows that run right, right for rows that run left.
  const labels = Array.from({ length: ROWS }, (_, k) => { const y = top + k * gap + 4, odd = k % 2; return `<text class="sl" x="${odd ? x1 + r + 12 : x0 - r - 12}" y="${y}" text-anchor="${odd ? "start" : "end"}">${h12(rowT(k) + S.offset).replace(":00", "")}</text>`; }).join("");
  svg.innerHTML = labels + `<path class="sk track" d="${track}"/>${segs}${backs}<circle class="tip-ring" cx="${tx}" cy="${ty}" r="7"/><circle class="tip" cx="${tx}" cy="${ty}" r="6"/>`;
}
setInterval(() => { if (shown === "day" && !document.hidden) { drawSnake(); const ar = $("arrow"); if (ar) { const [a, z] = win_; ar.style.left = Math.max(0, Math.min(100, ((Date.now() / 60000 - a) / (z - a)) * 100)) + "%"; } } }, 1000);
function drawDay() {
  if (!$("plan")) return;
  const now = S.now, local = (m) => m + S.offset;
  const base = Math.floor(local(now - 240) / 1440) * 1440 - S.offset;
  const wake = base + S.profile.wake, sleep = base + (S.profile.sleep < 12 * 60 ? S.profile.sleep + 1440 : S.profile.sleep);
  // "Now" moves in whole-hour steps, so the arrow travels across the row instead of staying pinned.
  const hourStart = Math.floor((now + S.offset) / 60) * 60 - S.offset;
  let [a, z] = view === "day" ? [wake, Math.max(sleep, wake + 600)] : [hourStart - 60, hourStart + 300];
  const P = (t) => ((t - a) / (z - a)) * 100;
  const cur = S.current;
  $("plan").innerHTML = S.tasks.filter((t) => t.start).map((t) => { const len = t.kind === "anchor" || t.kind === "rest" ? Math.min(t.mins, 45) : t.mins; return `<div class="blk ${isWork(t) ? "p" : "f"}${t.done ? " done" : ""}${t.id === cur && !t.done ? " cur" : ""}" style="left:${P(t.start)}%;width:${Math.max(0.5, P(t.start + len) - P(t.start))}%" title="${esc(t.title)}">${esc(t.title)}</div>`; }).join("");
  win_ = [a, z];
  // The snake always shows the whole day, wake to bedtime, so the dot really travels across it.
  snakeWin_ = [Math.min(wake, S.plan_start || wake), Math.max(sleep, now + 60, wake + 600)];
  $("arrow").style.left = Math.max(0, Math.min(100, P(Date.now() / 60000))) + "%";
  drawSnake();
  const step = z - a <= 480 ? 60 : z - a <= 900 ? 120 : 180;
  let ax = "";
  for (let t = Math.ceil((a + 20 + S.offset) / step) * step - S.offset; t < z - 15; t += step) ax += `<span style="left:${P(t)}%">${h12(t + S.offset).replace(":00", "")}</span>`;
  $("axis").innerHTML = ax;
  const on = S.stats.on_plan_min;
  $("onplan").innerHTML = `${dur(on)}<small>on plan</small>`;
  $("stF").textContent = dur(on);
  $("stD").textContent = S.stats.drift_min + "M";
  $("stC").textContent = (S.stats.came_back || []).length;
  const next = S.tasks.find((t) => !t.done && t.id !== S.current);
  $("stN").textContent = next ? next.title + (next.start ? " " + h12(Math.max(next.start, now) + S.offset) : "") : "Nothing left";
}

// ---------- Evening ----------
function evening() {
  const items = (S.unsorted || []).map(([item, title, mins], i) => ({ item, title, mins, c: ["var(--plan)", "var(--coral)", "var(--fun)"][i % 3] }));
  const mainT = S.tasks.find((t) => t.main);
  const ended = S.screen === "evening";
  app.innerHTML = titlebar() + `<main class="flow"><h2 class="disp">Looking back</h2>
    <p style="font-size:18px;margin:0">On plan for <b>${dur(S.stats.on_plan_min).toLowerCase()}</b>. You came back <b>${(S.stats.came_back || []).length}</b> times${mainT ? `, and your main task is ${mainT.done ? "done" : "still open"}` : ""}.</p>
    <div${items.length ? "" : " hidden"}><div class="lbl" style="margin-top:28px">Sort a few things</div>
    <div class="stack" id="stack"></div>
    <div class="sortbar">${pb("Distraction", { tone: "ghost", icon: "left", left: true, cls: "sm", id: "distr" })}<span>Was it helpful or a distraction?</span>${pb("Useful", { tone: "plan", cls: "sm", id: "useful" })}</div></div>
    ${S.sparks.length ? `<div class="lbl" style="margin-top:28px">Sparks</div>${S.sparks.map(([t, s]) => `<div class="spark">${esc(s)}<small>${new Date(t * 60000).toLocaleDateString()}</small></div>`).join("")}` : ""}
    <div class="lbl" style="margin-top:28px">Tomorrow</div><p style="margin:0">${esc(S.tasks.filter((t) => !t.done && isWork(t)).map((t) => t.title).join(", ") || "Nothing left over")}</p>
    <div class="foot">${ended ? "<span></span>" : pb("Back to today", { tone: "ghost", icon: "left", left: true, id: "backday" })}${pb("Set up tomorrow", { id: "tomorrow" })}</div></main>`;
  wireTitlebar();
  const stack = $("stack");
  stack.innerHTML = '<div class="done-msg">All sorted</div>';
  const cards = items.map((x) => { const d = document.createElement("div"); d.className = "sc"; d.style.background = x.c; d.innerHTML = `<b class="disp">${esc(x.title)}</b><small>${x.mins} min</small><span class="stamp"></span>`; d.dataset.item = x.item; stack.appendChild(d); return d; });
  const lay = () => cards.forEach((c, i) => { c.style.zIndex = 10 - i; c.style.transform = i ? `translateY(${i * 8}px) scale(${1 - i * 0.04})` : "none"; c.style.opacity = i > 2 ? 0 : 1; });
  const fling = (dir, btn) => { const c = cards.shift(); if (!c) return; c.style.transform = `translateX(${dir * 120}%) rotate(${dir * 10}deg)`; c.style.opacity = 0; if (dir > 0) burst(btn || $("useful")); snd(dir > 0 ? "useful" : "trash"); call("sort", { item: c.dataset.item, useful: dir > 0 }); setTimeout(() => c.remove(), 300); lay(); };
  lay();
  $("useful").onclick = (e) => fling(1, e.currentTarget);
  $("distr").onclick = () => fling(-1);
  let sx = null, sc = null;
  stack.addEventListener("pointerdown", (e) => { sc = cards[0]; if (!sc || !sc.contains(e.target)) return; sx = e.clientX; sc.style.transition = "none"; sc.setPointerCapture(e.pointerId); });
  stack.addEventListener("pointermove", (e) => { if (sx === null) return; const dx = e.clientX - sx; sc.style.transform = `translateX(${dx}px) rotate(${dx / 20}deg)`; const s = sc.querySelector(".stamp"); s.textContent = dx > 0 ? "Useful" : "Distraction"; s.style.opacity = Math.min(1, Math.abs(dx) / 80); });
  stack.addEventListener("pointerup", (e) => { if (sx === null) return; const dx = e.clientX - sx; sx = null; sc.style.transition = ""; if (Math.abs(dx) > 80) fling(Math.sign(dx), $("useful")); else { sc.style.transform = "none"; sc.querySelector(".stamp").style.opacity = 0; } });
  if ($("backday")) $("backday").onclick = () => { snd("tap"); shown = ""; draw(S.screen); };
  $("tomorrow").onclick = async () => { snd("chime"); await call("new_day"); shown = ""; refresh(); };
}

// ---------- Claim card inside the app ----------
const claimEl = document.createElement("div");
claimEl.className = "claim";
claimEl.innerHTML = `<span class="vb">${VICTORY}</span><div><b class="disp" id="claimT"></b><small id="claimS"></small></div>${pb("Not yet", { tone: "ghost", icon: "", id: "claimNo", cls: "sm" })}${pb("Claim", { tone: "plan", icon: "check", id: "claimYes", cls: "sm" })}`;
document.body.appendChild(claimEl);
let claimTask = null;
on("claim", (m) => { claimTask = m.task; $("claimT").textContent = m.title + " done"; $("claimS").textContent = m.detail; claimEl.classList.add("show"); snd("open"); });
$("claimYes").onclick = async (e) => { burst(e.currentTarget); snd("done"); const xp = await call("claim", { task: claimTask }); if (xp) gain(xp); setTimeout(() => claimEl.classList.remove("show"), 420); refresh(); };
$("claimNo").onclick = () => { claimEl.classList.remove("show"); snd("close"); };

// ---------- Updates ----------
const upd = document.createElement("div");
upd.className = "claim upd";
upd.innerHTML = `<div><b class="disp" id="updT"></b></div>${pb("Later", { tone: "ghost", icon: "", id: "updNo", cls: "sm" })}${pb("Update", { id: "updYes", cls: "sm" })}`;
document.body.appendChild(upd);
on("update", (v) => {
  if (upd.classList.contains("show")) return;
  $("updT").textContent = `Bobbin ${String(v.version).replace(/\.0$/, "")} is ready`;
  upd.classList.add("show"); snd("chime");
});
on("update_progress", (p) => { const l = $("updYes").querySelector(".lb"); if (l) l.textContent = p + "%"; });
$("updNo").onclick = () => { upd.classList.remove("show"); snd("close"); };
$("updYes").onclick = async (e) => {
  burst(e.currentTarget); snd("done");
  $("updYes").querySelector(".lb").textContent = "0%"; $("updYes").disabled = true;
  try { await call("install_update"); } catch (err) { showToast("Update failed: " + err); $("updYes").disabled = false; $("updYes").querySelector(".lb").textContent = "Update"; }
};

// ---------- Router ----------
function draw(screen) {
  shown = screen;
  shownOnce = false;
  segEls.length = 0;
  if (screen === "onboarding") onboarding();
  else if (screen === "morning") morning();
  else if (screen === "evening") evening();
  else dashboard();
  requestAnimationFrame(() => reveal(app));
}
async function refresh() {
  S = await call("state");
  if (shown === "evening" && S.screen === "day") return;
  if (S.screen !== shown) draw(S.screen);
  else if (shown === "day") update();
  else if (shown === "morning") morning();
}
on("state", (st) => {
  S = st;
  const bs = $("bstat");
  if (bs) { bs.classList.toggle("on", S.browser); bs.innerHTML = `<i></i>${S.browser ? "Browser connected" : "Waiting for the browser"}`; }
  if (shown === "day") update();
  else if (S.screen !== shown && shown !== "onboarding" && !(shown === "evening" && S.screen === "day")) draw(S.screen);
  else updateTitlebar();
});
refresh();
