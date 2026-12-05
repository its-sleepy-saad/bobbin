// The always-on-top card: shows nudges, the "which material" picker, the breath and claims when the browser isn't in front.
import "./style.css";
import { call, on } from "./api.js";
import { ICON, VICTORY, burst, esc, pb, savedTheme, setTheme, snd } from "./fx.js";

setTheme(savedTheme());
const nc = document.getElementById("nc");
const tone = { drift: "var(--coral)", work_due: "var(--coral)", fun_done: "var(--fun)", pre_break: "var(--fun)", body_break: "var(--fun)", wind_down: "var(--plan)", break_over: "var(--fun)" };
const SWITCHING = ["drift", "work_due", "fun_done", "break_over"];

let ticker = 0;
// When each off-course stretch started, by nudge id: the card can be shown again (a fallback, a re-send) without the clock jumping back.
const since = new Map();
const clock = (s) => (s >= 3600 ? Math.floor(s / 3600) + ":" + String(Math.floor(s / 60) % 60).padStart(2, "0") : Math.floor(s / 60)) + ":" + String(s % 60).padStart(2, "0");

function stop() { clearInterval(ticker); }
// A card that isn't focused can swallow the first click; take focus as soon as the mouse is over it.
nc.addEventListener("pointerenter", () => call("card_focus"));
function close(after) {
  stop();
  nc.classList.remove("show");
  setTimeout(() => { call("hide_card"); after && after(); }, 220);
}
function present(sound = "open") {
  nc.classList.remove("show");
  void nc.offsetWidth;
  call("fit_card", { height: nc.offsetHeight + 24 });
  nc.classList.add("show");
  if (sound) snd(sound);
}

function nudge(n, m) {
  stop();
  const hot = n.off_secs > 0;
  nc.className = "nc" + (hot ? " hot" : "");
  const switching = !!n.task && SWITCHING.includes(n.kind);
  if (hot) {
    if (!since.has(n.id)) since.set(n.id, Date.now() - n.off_secs * 1000);
    const t0 = since.get(n.id), secs = () => Math.max(n.off_secs, Math.floor((Date.now() - t0) / 1000));
    nc.innerHTML = `<div class="ocb"><i class="rec"></i><div><b id="tk">${clock(secs())}</b><span>Off course</span></div></div>
      <div class="acts">${pb(esc(n.primary), { id: "pri" })}<button class="ghostb" id="sec">${esc(n.secondary)}</button></div>`;
    const tk = document.getElementById("tk");
    ticker = setInterval(() => { tk.textContent = clock(secs()); }, 1000);
  } else {
    const c = tone[n.kind] || "var(--plan)";
    nc.innerHTML = `<span class="kl" style="color:${c}">${esc(n.label)}</span><b class="disp">${esc(n.title)}</b>${n.body ? `<p>${esc(n.body)}</p>` : ""}
      ${n.kind === "reflect" || n.kind === "recall" ? '<input id="txt" maxlength="200" aria-label="Your answer">' : ""}
      <div class="row">${pb(esc(n.secondary), { tone: "ghost", icon: "", id: "sec", cls: "sm" })}${pb(esc(n.primary), { id: "pri", cls: "sm", tone: n.kind === "break_over" || n.kind === "pre_break" ? "fun" : "" })}</div>`;
  }
  const txt = () => document.getElementById("txt")?.value || null;
  const answer = () => call("respond", { id: n.id, primary: true, text: txt() });
  document.getElementById("pri").onclick = async (e) => {
    burst(e.currentTarget.querySelector(".ic") || e.currentTarget);
    snd(switching ? "chime" : "useful");
    const r = await answer();
    // With several materials, the "which one" card replaces this one; otherwise the breath (if on) takes over the screen.
    if (!r?.materials) close();
  };
  document.getElementById("sec").onclick = async () => { snd("soft"); await call("respond", { id: n.id, primary: false, text: txt() }); close(); };
}

function materials(m) {
  stop();
  nc.className = "nc";
  nc.innerHTML = `<span class="kl" style="color:var(--plan)">Switch to ${esc(m.title)}</span><b class="disp">Which one?</b>
    <div class="mats">${m.items.map((it, i) => `<button class="mat" data-i="${i}"><span class="k ${esc(it.kind)}">${esc(it.kind)}</span><span class="n"><span>${esc(it.title)}</span>${it.sub ? `<small>${esc(it.sub)}</small>` : ""}</span><span class="go">${ICON.right}</span></button>`).join("")}</div>
    <div class="row">${pb("Not now", { tone: "ghost", icon: "", id: "sec", cls: "sm" })}</div>`;
  nc.querySelectorAll(".mat").forEach((b) => b.onclick = () => {
    burst(b.querySelector(".go"));
    snd("chime");
    call("pick_material", { task: m.task, i: +b.dataset.i });
    close();
  });
  document.getElementById("sec").onclick = () => { snd("close"); close(); };
}

function claim(m) {
  stop();
  nc.className = "nc";
  nc.innerHTML = `<div class="row" style="gap:14px;align-items:center"><span class="vb">${VICTORY}</span><div style="flex:1"><b class="disp">${esc(m.title)} done</b><p>${esc(m.detail)}</p></div></div>
    <div class="row">${pb("Not yet", { tone: "ghost", icon: "", id: "sec", cls: "sm" })}${pb("Claim", { tone: "plan", icon: "check", id: "pri", cls: "sm" })}</div>`;
  document.getElementById("pri").onclick = async (e) => { burst(e.currentTarget); snd("done"); await call("claim", { task: m.task }); setTimeout(() => close(), 420); };
  document.getElementById("sec").onclick = () => { snd("close"); close(); };
}

on("card", (m) => {
  if (m.type === "nudge") nudge(m.nudge, m);
  else if (m.type === "claim") claim(m);
  else if (m.type === "materials") materials(m);
  else return;
  present();
});
call("card_ready");
