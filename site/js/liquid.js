// Liquid headings: the cursor plucks the letters right under it, and the bump travels out through the
// whole heading as a wave, letter to letter and line to line, then dies down. Each letter is a mass on a
// spring tied to its neighbours. Transform only; it runs only while something moves.
import { reduce } from "./site.js";

const R = 44;             // reach of the cursor, px: small, so you pluck a letter or two
const PULL = 6000;        // how hard the cursor lifts what's under it, px/s²
const HOME = 40;          // pull of each letter back to its place
const LINK = 700;         // pull between neighbours: this is what carries the wave
const DAMP = 2.0;         // low, so the wave reaches the far end before it fades
const CROSS = .4;         // how strongly lines pass the wave to the line above and below

export function liquid(sel = ".sec h1.disp, .sec h2.disp") {
  if (reduce || !matchMedia("(pointer: fine)").matches) return;
  const heads = [...document.querySelectorAll(sel)].map((h) => ({ h, chars: null }));
  if (!heads.length) return;
  let px = -1e4, py = -1e4, vx = 0, lastX = 0, lastT = 0, raf = 0, prev = 0;

  // Split a heading into letters once its words have finished arriving (the reveal animates the words).
  const split = (o) => {
    if (o.chars || o.h.querySelector(".rv")) return false;
    const tw = document.createTreeWalker(o.h, NodeFilter.SHOW_TEXT), nodes = [];
    for (let n; (n = tw.nextNode()); ) if (n.data.trim()) nodes.push(n);
    nodes.forEach((n) => {
      const f = document.createDocumentFragment();
      for (const c of n.data) {
        if (/\s/.test(c)) { f.append(c); continue; }
        const s = document.createElement("span"); s.className = "ch"; s.textContent = c; f.append(s);
      }
      n.replaceWith(f);
    });
    o.chars = [...o.h.querySelectorAll(".ch")].map((el) => ({ el, cx: 0, cy: 0, y: 0, v: 0, n: [] }));
    measure(o);
    return true;
  };
  const measure = (o) => {
    if (!o.chars) return;
    o.chars.forEach((c) => { c.el.style.transform = ""; });
    const sx = scrollX, sy = scrollY;
    o.chars.forEach((c) => { const r = c.el.getBoundingClientRect(); c.cx = r.left + r.width / 2 + sx; c.cy = r.top + r.height * .55 + sy; });
    const r = o.h.getBoundingClientRect(); o.box = { l: r.left + sx - R, r: r.right + sx + R, t: r.top + sy - R, b: r.bottom + sy + R };
    // Lines, then links: each letter to the one before and after on its line, and to the nearest letter
    // on the line above and below, so a wave can go round the corner to the next line.
    const lines = [];
    o.chars.forEach((c) => { let L = lines.find((l) => Math.abs(l.y - c.cy) < 12); if (!L) lines.push((L = { y: c.cy, cs: [] })); L.cs.push(c); c.n = []; });
    lines.sort((a, b) => a.y - b.y).forEach((L) => L.cs.sort((a, b) => a.cx - b.cx));
    lines.forEach((L, li) => {
      L.cs.forEach((c, i) => {
        if (i) c.n.push([L.cs[i - 1], 1]);
        if (i < L.cs.length - 1) c.n.push([L.cs[i + 1], 1]);
        [lines[li - 1], lines[li + 1]].forEach((M) => { if (!M) return; let best = M.cs[0]; M.cs.forEach((d) => { if (Math.abs(d.cx - c.cx) < Math.abs(best.cx - c.cx)) best = d; }); if (Math.abs(best.cx - c.cx) < 40) c.n.push([best, CROSS]); });
      });
    });
  };

  const near = (o) => o.box && px > o.box.l && px < o.box.r && py > o.box.t && py < o.box.b;

  const step = (t) => {
    const dt = Math.min(.033, (t - (prev || t)) / 1000) || .016; prev = t;
    let busy = false;
    heads.forEach((o) => {
      if (!o.chars) return;
      const hot = near(o);
      // two half steps keep the stiff links stable
      for (let k = 0; k < 2; k++) {
        const h = dt / 2;
        o.chars.forEach((c) => {
          let a = -HOME * c.y - DAMP * c.v;
          for (const [d, w] of c.n) a += LINK * w * (d.y - c.y);
          if (hot) { const dx = c.cx - px, dy = c.cy - py, f = Math.exp(-(dx * dx + dy * dy) / (R * R)); if (f > .01) a -= PULL * f; }
          c.v += a * h;
        });
        // keep lines from running into each other at the peak
        o.chars.forEach((c) => { c.y += c.v * h; if (c.y < -26) { c.y = -26; c.v *= -.3; } else if (c.y > 18) { c.y = 18; c.v *= -.3; } });
      }
      o.chars.forEach((c, i) => {
        const moving = Math.abs(c.y) > .08 || Math.abs(c.v) > .8;
        if (moving) {
          busy = true;
          // stretch when lifted, squash when dipped; lean with the slope of the wave around it
          const s = Math.max(-.14, Math.min(.3, -c.y / 70));
          const prevY = (o.chars[i - 1] || c).y, nextY = (o.chars[i + 1] || c).y;
          const lean = Math.max(-12, Math.min(12, (prevY - nextY) * .45));
          c.el.style.transform = `translateY(${c.y.toFixed(2)}px) skewX(${lean.toFixed(2)}deg) scale(${(1 - s * .3).toFixed(3)},${(1 + s).toFixed(3)})`;
          c.on = true;
        } else if (c.on) { c.el.style.transform = ""; c.on = false; c.y = c.v = 0; }
      });
      if (hot) busy = true;
    });
    raf = busy ? requestAnimationFrame(step) : 0;
    if (!raf) prev = 0;
  };
  const wake = () => { if (!raf) raf = requestAnimationFrame(step); };

  addEventListener("pointermove", (e) => {
    const t = performance.now(), x = e.clientX + scrollX;
    if (lastT) vx = vx * .6 + ((x - lastX) / Math.max(1, t - lastT)) * 1000 * .4;
    lastX = x; lastT = t; px = x; py = e.clientY + scrollY;
    for (const o of heads) {
      if (!o.chars) { const r = o.h.getBoundingClientRect(); if (e.clientX > r.left - R && e.clientX < r.right + R && e.clientY > r.top - R && e.clientY < r.bottom + R) split(o); }
      if (near(o)) { wake(); break; }
    }
  }, { passive: true });
  addEventListener("pointerleave", () => { px = py = -1e4; wake(); });
  document.addEventListener("pointerout", (e) => { if (!e.relatedTarget) { px = py = -1e4; wake(); } });
  let rt; addEventListener("resize", () => { clearTimeout(rt); rt = setTimeout(() => heads.forEach(measure), 150); });
  // Layout above a heading can shift after load (fonts, frames, Bobby's headroom): re-measure now and then.
  new ResizeObserver(() => heads.forEach(measure)).observe(document.body);
}
