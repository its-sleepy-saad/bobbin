// Sound, sprinkles, the victory sign and the morphing toggle: the small things that make actions feel done.
export const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;

export const VICTORY = '<svg viewBox="0 0 24 24" aria-hidden="true"><g fill="#1b1b1d"><rect x="7.4" y=".6" width="3.2" height="13.4" rx="1.6" transform="rotate(-21 9 13)"/><rect x="13.4" y=".6" width="3.2" height="13.4" rx="1.6" transform="rotate(21 15 13)"/><rect x="5.8" y="12" width="12.4" height="10" rx="4"/></g><path d="M9.4 15.6h5.6M9.4 18.4h5.6M5.8 16.4c1.6.2 3 1.1 3.8 2.6" stroke="var(--c,#fff)" stroke-width="1.3" stroke-linecap="round" fill="none"/></svg>';

let ac = null;
let played = false;
export let soundOn = (() => { try { return localStorage.getItem("bobbin.sound") !== "off"; } catch { return true; } })();
export function setSound(on) { soundOn = on; try { localStorage.setItem("bobbin.sound", on ? "on" : "off"); } catch {} }

const warm = () => { try { ac = ac || new AudioContext(); if (ac.state === "suspended") ac.resume(); } catch {} };
addEventListener("pointerdown", warm, { capture: true });
addEventListener("keydown", warm, { capture: true });

// The audio engine can be asleep (it starts paused and pauses when the window hides).
// Wake it and play once it's running, so no click goes silent.
export function snd(kind) {
  played = true;
  if (!soundOn) return;
  try { ac = ac || new AudioContext(); } catch { return; }
  if (ac.state === "running") play(kind);
  else ac.resume().then(() => play(kind)).catch(() => {});
}
// Many laptops put the audio device to sleep between sounds, swallowing the start of a short click.
// A silent signal keeps it awake while Bobbin is on screen; it stops when Bobbin is hidden.
let hum = null;
function keepAwake() {
  if (!ac || hum) return;
  try {
    const src = ac.createConstantSource(), g = ac.createGain();
    src.offset.value = 1; g.gain.value = 0.00001;
    src.connect(g).connect(ac.destination); src.start();
    hum = src;
  } catch {}
}
const wake = () => { if (!ac) return; keepAwake(); if (ac.state !== "running") ac.resume().catch(() => {}); };
addEventListener("focus", wake);
addEventListener("pointerdown", () => { try { ac = ac || new AudioContext(); } catch { return; } wake(); }, { capture: true });
document.addEventListener("visibilitychange", () => { if (!ac) return; if (document.hidden) ac.suspend().catch(() => {}); else wake(); });

function play(kind) {
  try {
    const t = ac.currentTime + 0.01;
    const tone = (f1, f2, dur, vol, type, delay) => {
      const d = delay || 0, o = ac.createOscillator(), g = ac.createGain();
      o.type = type || "sine"; o.frequency.setValueAtTime(f1, t + d);
      if (f2) o.frequency.exponentialRampToValueAtTime(f2, t + d + dur);
      g.gain.setValueAtTime(0, t + d); g.gain.linearRampToValueAtTime(vol, t + d + 0.005); g.gain.exponentialRampToValueAtTime(0.0001, t + d + dur);
      o.connect(g).connect(ac.destination); o.start(t + d); o.stop(t + d + dur + 0.03);
    };
    const swoosh = (f1, f2, dur, vol, delay) => {
      const d = delay || 0, n = ac.createBuffer(1, Math.max(1, (ac.sampleRate * dur) | 0), ac.sampleRate), c = n.getChannelData(0);
      for (let i = 0; i < c.length; i++) c[i] = Math.random() * 2 - 1;
      const src = ac.createBufferSource(), bp = ac.createBiquadFilter(), g = ac.createGain();
      src.buffer = n; bp.type = "bandpass"; bp.Q.value = 1.2;
      bp.frequency.setValueAtTime(f1, t + d); bp.frequency.exponentialRampToValueAtTime(f2, t + d + dur);
      g.gain.setValueAtTime(0, t + d); g.gain.linearRampToValueAtTime(vol, t + d + dur * 0.3); g.gain.exponentialRampToValueAtTime(0.0001, t + d + dur);
      src.connect(bp).connect(g).connect(ac.destination); src.start(t + d); src.stop(t + d + dur);
    };
    ({
      tap: () => tone(720, 540, 0.05, 0.04),
      notch: () => { tone(1500, 900, 0.018, 0.05, "square"); tone(170, null, 0.04, 0.06, "triangle"); },
      snap: () => { tone(520, 780, 0.06, 0.045, "triangle"); tone(1040, null, 0.03, 0.015, "sine", 0.05); },
      add: () => { tone(988, null, 0.08, 0.055, "triangle"); tone(1319, null, 0.16, 0.06, "triangle", 0.07); tone(2637, null, 0.12, 0.015, "sine", 0.09); },
      done: () => { [523, 659, 784, 1047].forEach((f, i) => tone(f, null, 0.22, 0.055, "triangle", i * 0.06)); tone(2093, null, 0.35, 0.02, "sine", 0.24); tone(1568, null, 0.4, 0.03, "sine", 0.26); swoosh(2000, 5000, 0.25, 0.02, 0.2); },
      useful: () => { [659, 831, 988, 1319].forEach((f, i) => tone(f, null, 0.2, 0.05, "triangle", i * 0.05)); tone(2637, null, 0.3, 0.018, "sine", 0.2); swoosh(1200, 3200, 0.18, 0.025); },
      trash: () => { swoosh(2400, 300, 0.22, 0.07); tone(420, 140, 0.16, 0.05, "triangle", 0.02); tone(110, 70, 0.14, 0.09, "sine", 0.14); swoosh(600, 200, 0.1, 0.04, 0.12); },
      soft: () => tone(300, 200, 0.11, 0.045),
      focus: () => tone(620, 880, 0.08, 0.022),
      grab: () => { tone(260, null, 0.05, 0.05, "triangle"); tone(1300, null, 0.02, 0.012); },
      detent: () => { tone(1600, 1200, 0.012, 0.035, "square"); tone(220, null, 0.03, 0.03, "triangle"); },
      settle: () => { tone(180, 120, 0.06, 0.08, "triangle"); tone(1500, null, 0.015, 0.02, "square"); tone(880, null, 0.12, 0.03, "sine", 0.03); },
      open: () => swoosh(500, 1600, 0.18, 0.05),
      close: () => swoosh(1500, 450, 0.16, 0.04),
      chime: () => { tone(660, null, 0.35, 0.05); tone(990, null, 0.4, 0.04, "sine", 0.08); },
    })[kind]();
  } catch {}
}
// Any button without its own sound gets a soft tap.
document.addEventListener("click", () => { played = false; }, true);
document.addEventListener("click", (e) => { if (!played && e.target.closest("button,.chip,[role=button]")) snd("tap"); });

const SPR = ["--plan", "--coral", "--fun"];
export function burst(el) {
  if (reduce || !el) return;
  const r = el.getBoundingClientRect(), cx = r.left + r.width / 2, cy = r.top + r.height / 2, cs = getComputedStyle(document.body);
  for (let i = 0; i < 26; i++) {
    const p = document.createElement("i");
    p.className = "sprk";
    const w = 4 + Math.random() * 4, h = Math.random() < 0.5 ? w : w * 2.2;
    p.style.cssText = `left:${cx - w / 2}px;top:${cy - h / 2}px;width:${w}px;height:${h}px;background:${cs.getPropertyValue(SPR[i % 3]).trim()};border-radius:${Math.random() < 0.4 ? "50%" : "2px"}`;
    document.body.appendChild(p);
    const a = -Math.PI / 2 + (Math.random() - 0.5) * Math.PI * 1.3, d = 50 + Math.random() * 90, dx = Math.cos(a) * d, dy = Math.sin(a) * d, rot = (Math.random() - 0.5) * 720;
    p.animate([{ transform: "translate(0,0)", opacity: 1 }, { transform: `translate(${dx}px,${dy}px) rotate(${rot / 2}deg)`, opacity: 1, offset: 0.45 }, { transform: `translate(${dx * 1.15}px,${dy + 70}px) rotate(${rot}deg)`, opacity: 0 }], { duration: 760 + Math.random() * 320, easing: "cubic-bezier(.2,.8,.3,1)" }).onfinish = () => p.remove();
  }
}

// Segmented toggle: stretches toward the target, then snaps into place.
export function seg(el, start, onPick) {
  const btns = [...el.querySelectorAll("button")], ind = el.querySelector("i");
  let cur = start;
  const box = (b) => ({ l: b.offsetLeft, w: b.offsetWidth });
  const place = () => { const b = box(btns[cur]); ind.style.left = b.l + "px"; ind.style.width = b.w + "px"; if (btns[cur].dataset.c) ind.style.background = btns[cur].dataset.c; btns.forEach((x, i) => x.classList.toggle("on", i === cur)); };
  btns.forEach((b, i) => b.onclick = () => {
    if (i === cur) return;
    const a = box(btns[cur]), z = box(b);
    cur = i;
    btns.forEach((x, k) => x.classList.toggle("on", k === i));
    if (b.dataset.c) ind.style.background = b.dataset.c;
    if (!reduce && ind.animate) {
      const mid = z.l > a.l ? { left: a.l + "px", width: z.l + z.w - a.l + "px" } : { left: z.l + "px", width: a.l + a.w - z.l + "px" };
      ind.animate([{ left: a.l + "px", width: a.w + "px", easing: "cubic-bezier(.32,.72,0,1)" }, Object.assign(mid, { offset: 0.45, easing: "cubic-bezier(.34,1.56,.64,1)" }), { left: z.l + "px", width: z.w + "px" }], { duration: 320 });
    }
    ind.style.left = z.l + "px"; ind.style.width = z.w + "px";
    snd("snap");
    onPick && onPick(i, b);
  });
  place();
  new ResizeObserver(place).observe(el);
}

export const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
export const hm = (m) => { m = ((Math.round(m) % 1440) + 1440) % 1440; return String(Math.floor(m / 60)).padStart(2, "0") + ":" + String(m % 60).padStart(2, "0"); };
/** 12-hour time: "11:30 PM". */
export const h12 = (m) => { m = ((Math.round(m) % 1440) + 1440) % 1440; const h = Math.floor(m / 60) % 12 || 12; return h + ":" + String(m % 60).padStart(2, "0") + (m < 720 ? " AM" : " PM"); };
const svg = (d, w = 2) => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${d}</svg>`;
export const ICON = {
  right: svg('<path d="M5 12h14M13 6l6 6-6 6"/>'),
  left: svg('<path d="M19 12H5M11 6l-6 6 6 6"/>'),
  plus: svg('<path d="M12 5v14M5 12h14"/>'),
  check: svg('<path d="M5 12.5l4.5 4.5L19 7.5"/>'),
  play: svg('<path d="M8 5.5v13l10-6.5z" fill="currentColor" stroke="none"/>'),
  search: svg('<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4 4"/>'),
  x: svg('<path d="M6 6l12 12M18 6L6 18"/>'),
  gear: '<svg viewBox="0 0 24 24" aria-hidden="true"><g fill="currentColor"><rect x="10.4" y="1.6" width="3.2" height="4.4" rx="1.1" transform="rotate(0 12 12)"/><rect x="10.4" y="1.6" width="3.2" height="4.4" rx="1.1" transform="rotate(45 12 12)"/><rect x="10.4" y="1.6" width="3.2" height="4.4" rx="1.1" transform="rotate(90 12 12)"/><rect x="10.4" y="1.6" width="3.2" height="4.4" rx="1.1" transform="rotate(135 12 12)"/><rect x="10.4" y="1.6" width="3.2" height="4.4" rx="1.1" transform="rotate(180 12 12)"/><rect x="10.4" y="1.6" width="3.2" height="4.4" rx="1.1" transform="rotate(225 12 12)"/><rect x="10.4" y="1.6" width="3.2" height="4.4" rx="1.1" transform="rotate(270 12 12)"/><rect x="10.4" y="1.6" width="3.2" height="4.4" rx="1.1" transform="rotate(315 12 12)"/></g><circle cx="12" cy="12" r="6.6" fill="none" stroke="currentColor" stroke-width="2.4"/><circle cx="12" cy="12" r="2.4" fill="none" stroke="currentColor" stroke-width="2"/></svg>',
  copy: svg('<rect x="8" y="8" width="11" height="11" rx="2.5"/><path d="M5 15V6.5A1.5 1.5 0 0 1 6.5 5H15"/>'),
};
/** Pill button with a coloured icon circle: tone is "" (coral, actions), "plan", "fun" or "ghost". */
export const pb = (label, { icon = "right", tone = "", id = "", left = false, cls = "", attrs = "" } = {}) =>
  `<button class="pb ${tone} ${left ? "l" : ""} ${cls}"${id ? ` id="${id}"` : ""} ${attrs}>${left ? `<span class="ic">${ICON[icon]}</span>` : ""}<span class="lb">${label}</span>${left ? "" : icon ? `<span class="ic">${ICON[icon]}</span>` : ""}</button>`;
export const dur = (m) => Math.floor(m / 60) + "H " + String(m % 60).padStart(2, "0") + "M";

// Daylight: light from 6 AM to 6 PM, dark the rest of the time.
const isDay = () => { const d = new Date(), h = d.getHours() + d.getMinutes() / 60; return h >= 6 && h < 18; };
let dayTimer = 0;
function paint(mode) { const r = document.documentElement; if (r.dataset.mode !== mode) { r.style.colorScheme = mode; r.dataset.mode = mode; } }
export function setTheme(v) {
  document.documentElement.dataset.theme = v;
  paint(v === "daylight" ? (isDay() ? "light" : "dark") : v);
  try { if (localStorage.getItem("bobbin.theme") !== v) localStorage.setItem("bobbin.theme", v); } catch {}
  clearInterval(dayTimer);
  if (v === "daylight") dayTimer = setInterval(() => paint(isDay() ? "light" : "dark"), 30000);
}
export function savedTheme() {
  try { return localStorage.getItem("bobbin.theme") || (matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark"); } catch { return "dark"; }
}
export const THEMES = ["dark", "light", "daylight"];
// The card and breath windows follow a theme change made in the main window.
addEventListener("storage", (e) => { if (e.key === "bobbin.theme" && e.newValue) setTheme(e.newValue); });

// Scroll bars show while something scrolls, then fade a second after it stops.
const sbTimers = new WeakMap();
addEventListener("scroll", (e) => {
  const el = e.target === document ? document.documentElement : e.target;
  if (!el.classList) return;
  el.classList.add("sb-on");
  clearTimeout(sbTimers.get(el));
  sbTimers.set(el, setTimeout(() => el.classList.remove("sb-on"), 1000));
}, { capture: true, passive: true });
// Pointing at the right edge of the window shows the page's bar too.
addEventListener("mousemove", (e) => {
  const h = document.getElementById("app");
  const near = h && e.clientX > innerWidth - 22 && h.scrollHeight > h.clientHeight;
  if (near) { h.classList.add("sb-on"); clearTimeout(sbTimers.get(h)); sbTimers.set(h, setTimeout(() => h.classList.remove("sb-on"), 1000)); }
}, { passive: true });

/**
 * Page-load reveal: everything on a fresh screen arrives out of a blur, top to bottom.
 * Headings come in word by word. Uses the Web Animations API, so nothing is left behind
 * on the elements once it ends, and later re-renders don't replay it.
 */
const BOX = ".card,section,.ti,.seg,.wwrap,.two,.list,.mat,.qr,.sc,.banner,.chips,details,.xp,.ar,.dstats>div,.steps,.dial,.lane,.snake";
const LEAF = "button,input,select,textarea,img,svg,.dot,.rvw,.pb,.tc";
const hidden = (e) => { const c = getComputedStyle(e); return c.visibility === "hidden" || +c.opacity < .02; };
export function reveal(root, { max = 900 } = {}) {
  if (!root || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  // Split plain headings into words.
  root.querySelectorAll("h1,h2,h3").forEach((h) => {
    if (h.children.length || !h.textContent.trim()) return;
    h.innerHTML = h.textContent.trim().split(/\s+/).map((w) => `<span class="rvw">${esc(w)}</span>`).join(" ");
  });
  const inLeaf = (e) => e.parentElement?.closest(LEAF);
  const els = [];
  for (const e of root.querySelectorAll("*")) {
    if (els.length > 180) break;
    if (e.closest(".tb") || inLeaf(e) || /^H[1-3]$/.test(e.tagName) && e.querySelector(".rvw")) continue;
    const leaf = e.matches(LEAF) || [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
    if (!leaf && !e.matches(BOX)) continue;
    const r = e.getBoundingClientRect();
    if (!r.width || !r.height || r.bottom < 0 || r.top > innerHeight + 40 || hidden(e)) continue;
    els.push(e);
  }
  // Containers fade in as surfaces; the things inside them come out of the blur.
  const isBox = (e) => !e.matches(LEAF) && els.some((o) => o !== e && e.contains(o));
  const rect = new Map(els.map((e) => [e, e.getBoundingClientRect()]));
  const top = Math.min(...els.map((e) => rect.get(e).top));
  els.sort((a, b) => rect.get(a).top - rect.get(b).top || rect.get(a).left - rect.get(b).left);
  els.forEach((e, i) => {
    const r = rect.get(e), box = isBox(e);
    const delay = Math.min(max, (r.top - top) * 0.5 + i * 10) - (box ? 60 : 0);
    e.animate(
      box ? [{ opacity: 0, translate: "0 10px" }, { opacity: 1, translate: "0 0" }]
          : [{ opacity: 0, filter: `blur(${e.classList.contains("rvw") ? 8 : 6}px)`, translate: "0 10px" }, { opacity: 1, filter: "blur(0)", translate: "0 0" }],
      { duration: box ? 480 : 620, delay: Math.max(0, delay), easing: "cubic-bezier(.2,.7,.2,1)", fill: "backwards" }
    );
  });
}
