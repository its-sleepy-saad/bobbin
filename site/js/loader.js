// One-shot opening: a thread runs across the screen, "bobbin" rises out of it, Bobby pops up on the end,
// and the sheet lifts away once the page has loaded (never later than 6 s in). Plays once per visit:
// coming back from How it learns skips it.
const OUT = "cubic-bezier(.32,.72,0,1)", HARD = "cubic-bezier(.83,0,.17,1)", SNAP = "cubic-bezier(.34,1.56,.64,1)";
const $ = (id) => document.getElementById(id);

function threadPath(mark) {
  const m = mark.getBoundingClientRect(), W = innerWidth;
  const y = m.bottom - m.height * .08, x0 = m.left - 6, x1 = m.right + 6;
  const ly = y - m.height * .55, lx = x0 - m.height * .5, r = m.height * .32;
  // in from the left on a slow wave, one loop just before the word, along the baseline, and out the right side
  return `M ${-40} ${y + 60} C ${W * .12} ${y + 120}, ${lx - r * 3} ${y + 10}, ${lx} ${y - 4}
          C ${lx + r * 1.6} ${y - 14}, ${lx + r * 1.4} ${ly}, ${lx} ${ly}
          C ${lx - r * 1.4} ${ly}, ${lx - r * 1.2} ${y}, ${x0} ${y} L ${x1} ${y}
          C ${x1 + (W - x1) * .35} ${y}, ${x1 + (W - x1) * .45} ${y - 90}, ${x1 + (W - x1) * .7} ${y - 70}
          S ${W - 30} ${y + 40}, ${W + 40} ${y + 10}`;
}

export async function loader() {
  const ld = $("ld");
  if (!ld) return;
  let seen = false;
  try { seen = sessionStorage.getItem("bobbin-ld") === "1"; sessionStorage.setItem("bobbin-ld", "1"); } catch {}
  if (seen) { ld.remove(); return; }
  const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const start = performance.now();
  let loaded = document.readyState === "complete";
  addEventListener("load", () => (loaded = true), { once: true });

  const mark = $("ldmark"), p = $("ldthread"), letters = [...mark.querySelectorAll("span")], bob = $("ldbob");
  await document.fonts.ready;

  if (reduce) { letters.forEach((s) => (s.style.opacity = 1)); bob.style.opacity = 1; }
  else {
    p.setAttribute("d", threadPath(mark));
    const L = p.getTotalLength();
    p.style.strokeDasharray = `${L} ${L}`;
    // 1. the thread runs across
    p.animate([{ strokeDashoffset: L }, { strokeDashoffset: 0 }], { duration: 1150, easing: "cubic-bezier(.45,.05,.25,1)", fill: "both" });
    // 2. the letters rise out of it as it passes under them
    letters.forEach((s, i) => s.animate(
      [{ opacity: 0, transform: "translateY(.28em)", filter: "blur(10px)" }, { opacity: 1, transform: "none", filter: "blur(0)" }],
      { duration: 620, delay: 520 + i * 55, easing: OUT, fill: "both" }));
    // 3. its tail follows it off the right side
    p.animate([{ strokeDashoffset: 0 }, { strokeDashoffset: -L }], { duration: 700, delay: 1000, easing: "cubic-bezier(.65,0,.35,1)", fill: "forwards" });
    // 4. Bobby pops up on the end of the word
    bob.animate([{ opacity: 0, transform: "translateY(.25em) scale(.3) rotate(-14deg)" }, { opacity: 1, transform: "translateY(0) scale(1.08) rotate(6deg)", offset: .7 }, { opacity: 1, transform: "none" }],
      { duration: 560, delay: 1150, easing: SNAP, fill: "both" });
    await new Promise((r) => setTimeout(r, 1760));
  }

  // wait for the page if it needs longer, never past 6 s from the start
  while (!loaded && performance.now() - start < 6000) await new Promise((r) => setTimeout(r, 80));

  // 5. lift away; the caller starts the page's own arrival as this begins
  const D = reduce ? 220 : 760;
  mark.animate([{ transform: "none" }, { transform: "translateY(-30vh)" }], { duration: D, easing: HARD, fill: "forwards" });
  const lift = ld.animate([{ transform: "none" }, { transform: "translateY(-105%)" }], { duration: D, easing: HARD, fill: "forwards" });
  lift.finished.then(() => ld.remove());
  await new Promise((r) => setTimeout(r, D * .45));
}
