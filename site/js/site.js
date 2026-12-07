// Shared by every page: theme, icons, sounds, keys that go down and come back up, and the section-snapping scroll.
const svg = (d) => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`;
export const ICON = {
  down: svg('<path d="M12 5v14M6 13l6 6 6-6"/>'),
  right: svg('<path d="M5 12h14M13 6l6 6-6 6"/>'),
  sun: svg('<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>'),
  moon: svg('<path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z"/>'),
};
document.querySelectorAll("[data-i]").forEach((e) => (e.innerHTML = ICON[e.dataset.i]));
export const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
export const hard = (t) => (t < .5 ? 16 * t ** 5 : 1 - (-2 * t + 2) ** 5 / 2); // ease in and out, quint
const quart = (t) => (t < .5 ? 8 * t ** 4 : 1 - (-2 * t + 2) ** 4 / 2);

// Theme: the toggle in the nav; the choice is remembered on this browser.
const themeBtn = document.getElementById("theme");
const showTheme = () => { if (themeBtn) themeBtn.innerHTML = ICON[document.documentElement.dataset.bt === "light" ? "moon" : "sun"]; };
showTheme();
themeBtn?.addEventListener("click", () => {
  const next = document.documentElement.dataset.bt === "light" ? "dark" : "light";
  document.documentElement.dataset.bt = next;
  try { sessionStorage.setItem("bobbin.site.theme", next); } catch {}
  document.querySelectorAll("iframe").forEach((f) => f.contentWindow?.postMessage({ bobbinTheme: next }, "*"));
  showTheme();
});

// Moving to the other page keeps the theme, even where storage is blocked: it rides along in the link.
document.addEventListener("click", (e) => {
  const a = e.target.closest("a[href]");
  if (!a) return;
  const h = a.getAttribute("href");
  if (!/^(\.\/|learn\.html|index\.html)/.test(h)) return;
  const u = new URL(a.href); u.searchParams.set("theme", document.documentElement.dataset.bt); a.href = u.href;
}, true);

// Sound: a soft, rounded tock when a 3D key goes down. Nothing else on the site makes a sound.
let ac = null;
export function snd() {
  try { ac = ac || new AudioContext(); } catch { return; }
  const go = () => {
    const t = ac.currentTime + .003, o = ac.createOscillator(), g = ac.createGain(), lp = ac.createBiquadFilter();
    o.type = "sine"; o.frequency.setValueAtTime(520, t); o.frequency.exponentialRampToValueAtTime(260, t + .05);
    lp.type = "lowpass"; lp.frequency.value = 1400;
    g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(.14, t + .004); g.gain.exponentialRampToValueAtTime(.0001, t + .07);
    o.connect(lp).connect(g).connect(ac.destination); o.start(t); o.stop(t + .09);
  };
  ac.state === "running" ? go() : ac.resume().then(go).catch(() => {});
}

// Keys: the light flips on press (thock) and flips back on release (tick).
document.addEventListener("pointerdown", (e) => {
  const k = e.target.closest(".pb,.key3");
  if (!k || e.button > 0) return;
  k.classList.add("down"); snd();
  const up = () => { k.classList.remove("down"); removeEventListener("pointerup", up); removeEventListener("pointercancel", up); };
  addEventListener("pointerup", up); addEventListener("pointercancel", up);
});

// Scroll is the browser's own. Reveal: headings come in word by word, everything else after them, top to bottom, out of a blur.
export function smoothScroll() {}
// Tilt: anything marked .tilt leans up to 10 degrees toward the pointer, also when the pointer is inside an app frame.
export function tilt() {
  if (reduce || !matchMedia("(hover: hover)").matches) return;
  const MAX = 10;
  document.querySelectorAll(".tilt").forEach((el) => {
    let raf = 0, nx = .5, ny = .5;
    const lean = (fx, fy, busy) => { if (busy) return; nx = fx; ny = fy; if (!raf) raf = requestAnimationFrame(() => { raf = 0; el.style.setProperty("--ry", (nx - .5) * MAX + "deg"); el.style.setProperty("--rx", -(ny - .5) * MAX + "deg"); }); };
    const rest = () => { el.style.setProperty("--ry", "0deg"); el.style.setProperty("--rx", "0deg"); };
    el.addEventListener("pointermove", (e) => { const r = el.getBoundingClientRect(); lean((e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height, e.buttons); });
    el.addEventListener("pointerleave", rest);
    const f = el.querySelector("iframe");
    if (f) f.addEventListener("load", () => { try {
      const d = f.contentDocument;
      d.addEventListener("pointermove", (e) => lean(e.clientX / f.width, e.clientY / f.height, e.buttons));
      d.addEventListener("pointerleave", rest); d.documentElement.addEventListener("mouseleave", rest);
    } catch {} });
  });
}

export function reveal() {
  tilt();
  if (!document.documentElement.classList.contains("rv-on")) return;
  const groups = [...document.querySelectorAll(".nav, .sec")];
  const io = new IntersectionObserver((es) => es.forEach((e) => {
    if (!e.isIntersecting) return;
    const el = e.target; el.classList.add("in"); io.unobserve(el);
    // Once it has arrived, hand the element back its own transitions (key presses, hovers).
    setTimeout(() => { el.classList.remove("rv", "in"); el.style.removeProperty("--d"); }, (parseFloat(el.style.getPropertyValue("--d")) || 0) + 900);
  }), { threshold: .12, rootMargin: "0px 0px -6% 0px" });
  groups.forEach((g) => {
    let d = 0;
    g.querySelectorAll("h1, h2").forEach((h) => {
      [...h.childNodes].forEach((n) => {
        // Punctuation right after a coloured word ("distracted," "back.") stays on its line, with that word.
        const lead = n.nodeType === 3 && n.textContent.match(/^[^\s\w]+/);
        if (lead && n.previousSibling && n.previousSibling.nodeType === 1) {
          const box = document.createElement("span"); box.className = "w rv";
          h.insertBefore(box, n.previousSibling); box.append(n.previousSibling.nextSibling === n ? n.previousSibling : n.previousSibling);
          box.append(lead[0]); n.textContent = n.textContent.slice(lead[0].length);
          box.firstChild.classList?.remove("w", "rv");
        }
        if (n.nodeType === 3) {
          const f = document.createDocumentFragment();
          n.textContent.split(/(\s+)/).forEach((w) => { if (!w) return; if (/^\s+$/.test(w)) return f.append(w); const s = document.createElement("span"); s.className = "w rv"; s.textContent = w; f.append(s); });
          h.replaceChild(f, n);
        } else if (n.nodeType === 1 && !n.classList.contains("w")) n.classList.add("w", "rv");
      });
    });
    g.querySelectorAll(".w, .brand, .navr > *, .lead, .cta, .stage, .frame, .slab, .steps li, .player, .end .pb").forEach((el) => {
      el.classList.add("rv"); el.style.setProperty("--d", d + "ms"); d += el.classList.contains("w") ? 55 : 90;
      // Start hidden right away: without this, an element already on screen fades *out* during its delay and pops back in.
      el.style.setProperty("transition", "none", "important");
      requestAnimationFrame(() => requestAnimationFrame(() => io.observe(el)));
    });
  });
  document.body.offsetHeight;
  document.querySelectorAll(".rv").forEach((el) => el.style.removeProperty("transition"));
  document.documentElement.classList.add("rv-ready");
}
