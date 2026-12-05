// The always-on-top card: shows nudges and claims when the browser isn't in front.
import "./style.css";
import { call, on } from "./api.js";
import { ICON, VICTORY, burst, esc, pb, savedTheme, setTheme, snd } from "./fx.js";

setTheme(savedTheme());
const nc = document.getElementById("nc");
const tone = { drift: "var(--coral)", work_due: "var(--coral)", fun_done: "var(--fun)", pre_break: "var(--fun)", body_break: "var(--fun)", wind_down: "var(--plan)", break_over: "var(--fun)" };

let ticker = 0;
const clock = (s) => (s >= 3600 ? Math.floor(s / 3600) + ":" + String(Math.floor(s / 60) % 60).padStart(2, "0") : Math.floor(s / 60)) + ":" + String(s % 60).padStart(2, "0");

function close(after) {
  clearInterval(ticker);
  nc.classList.remove("show");
  setTimeout(() => { call("hide_card"); after && after(); }, 220);
}

function nudge(n) {
  const c = tone[n.kind] || "var(--plan)";
  const hot = n.off_secs > 0;
  clearInterval(ticker);
  nc.classList.toggle("hot", hot);
  const head = hot
    ? `<div class="clock"><i></i><b id="tk">${clock(n.off_secs)}</b><span>off course</span></div>`
    : `<span class="kl" style="color:${c}">${esc(n.label)}</span><b class="disp">${esc(n.title)}</b>${n.body ? `<p>${esc(n.body)}</p>` : ""}`;
  nc.innerHTML = `${head}
    ${n.kind === "reflect" || n.kind === "recall" ? '<input id="txt" maxlength="200" aria-label="Your answer">' : ""}
    <div class="row">${pb(esc(n.secondary), { tone: "ghost", icon: "", id: "sec", cls: "sm" })}${pb(esc(n.primary), { id: "pri", cls: "sm", tone: n.kind === "break_over" || n.kind === "pre_break" ? "fun" : "" })}</div>`;
  if (hot) {
    // The clock keeps running while the card is up, so the cost stays visible.
    const t0 = Date.now(), tk = document.getElementById("tk");
    ticker = setInterval(() => { tk.textContent = clock(n.off_secs + Math.floor((Date.now() - t0) / 1000)); tk.classList.remove("t"); void tk.offsetWidth; tk.classList.add("t"); }, 1000);
  }
  const txt = () => document.getElementById("txt")?.value || null;
  document.getElementById("pri").onclick = async (e) => {
    burst(e.currentTarget); snd(n.kind === "drift" || n.kind === "work_due" ? "chime" : "useful");
    const r = await call("respond", { id: n.id, primary: true, text: txt() });
    // With more than one material, the "which one" card replaces this one.
    if (!r?.materials) close();
  };
  document.getElementById("sec").onclick = async () => { snd("soft"); await call("respond", { id: n.id, primary: false, text: txt() }); close(); };
}

function materials(m) {
  clearInterval(ticker);
  nc.classList.remove("hot");
  nc.innerHTML = `<span class="kl" style="color:var(--plan)">Switch to ${esc(m.title)}</span><b class="disp">Which one?</b>
    <div class="mats">${m.items.map((it, i) => `<button class="mat" data-i="${i}"><span class="k ${esc(it.kind)}">${esc(it.kind)}</span><span class="n"><span>${esc(it.title)}</span>${it.sub ? `<small>${esc(it.sub)}</small>` : ""}</span><span class="go">${ICON.right}</span></button>`).join("")}</div>
    <div class="row">${pb("Not now", { tone: "ghost", icon: "", id: "sec", cls: "sm" })}</div>`;
  nc.querySelectorAll(".mat").forEach((b) => b.onclick = () => { snd("chime"); burst(b.querySelector(".go")); call("pick_material", { task: m.task, i: +b.dataset.i }); close(); });
  document.getElementById("sec").onclick = () => { snd("close"); close(); };
}

function claim(m) {
  clearInterval(ticker);
  nc.classList.remove("hot");
  nc.innerHTML = `<div class="row" style="gap:14px;align-items:center"><span class="vb">${VICTORY}</span><div style="flex:1"><b class="disp">${esc(m.title)} done</b><p>${esc(m.detail)}</p></div></div>
    <div class="row">${pb("Not yet", { tone: "ghost", icon: "", id: "sec", cls: "sm" })}${pb("Claim", { tone: "plan", icon: "check", id: "pri", cls: "sm" })}</div>`;
  document.getElementById("pri").onclick = async (e) => { burst(e.currentTarget); snd("done"); await call("claim", { task: m.task }); setTimeout(() => close(), 420); };
  document.getElementById("sec").onclick = () => { snd("close"); close(); };
}

on("card", (m) => {
  if (m.type === "nudge") nudge(m.nudge);
  else if (m.type === "claim") claim(m);
  else if (m.type === "materials") materials(m);
  else return;
  nc.classList.remove("show");
  void nc.offsetWidth;
  call("fit_card", { height: nc.offsetHeight + 24 });
  nc.classList.add("show");
  snd("open");
});
call("card_ready");
