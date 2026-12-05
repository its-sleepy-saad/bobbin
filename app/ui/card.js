// The always-on-top card: shows nudges and claims when the browser isn't in front.
import "./style.css";
import { call, on } from "./api.js";
import { VICTORY, burst, esc, pb, savedTheme, setTheme, snd } from "./fx.js";

setTheme(savedTheme());
const nc = document.getElementById("nc");
const tone = { drift: "var(--coral)", work_due: "var(--coral)", fun_done: "var(--fun)", pre_break: "var(--fun)", body_break: "var(--fun)", wind_down: "var(--plan)", break_over: "var(--fun)" };

function close(after) {
  nc.classList.remove("show");
  setTimeout(() => { call("hide_card"); after && after(); }, 220);
}

function nudge(n) {
  const c = tone[n.kind] || "var(--plan)";
  nc.innerHTML = `<span class="kl" style="color:${c}">${esc(n.label)}</span><b class="disp">${esc(n.title)}</b>${n.body ? `<p>${esc(n.body)}</p>` : ""}
    ${n.kind === "reflect" || n.kind === "recall" ? '<input id="txt" maxlength="200" aria-label="Your answer">' : ""}
    <div class="row">${pb(esc(n.secondary), { tone: "ghost", icon: "", id: "sec", cls: "sm" })}${pb(esc(n.primary), { id: "pri", cls: "sm", tone: n.kind === "break_over" || n.kind === "pre_break" ? "fun" : "" })}</div>`;
  const txt = () => document.getElementById("txt")?.value || null;
  document.getElementById("pri").onclick = async (e) => { burst(e.currentTarget); snd(n.kind === "drift" || n.kind === "work_due" ? "chime" : "useful"); await call("respond", { id: n.id, primary: true, text: txt() }); close(); };
  document.getElementById("sec").onclick = async () => { snd("soft"); await call("respond", { id: n.id, primary: false, text: txt() }); close(); };
}

function claim(m) {
  nc.innerHTML = `<div class="row" style="gap:14px;align-items:center"><span class="vb">${VICTORY}</span><div style="flex:1"><b class="disp">${esc(m.title)} done</b><p>${esc(m.detail)}</p></div></div>
    <div class="row">${pb("Not yet", { tone: "ghost", icon: "", id: "sec", cls: "sm" })}${pb("Claim", { tone: "plan", icon: "check", id: "pri", cls: "sm" })}</div>`;
  document.getElementById("pri").onclick = async (e) => { burst(e.currentTarget); snd("done"); await call("claim", { task: m.task }); setTimeout(() => close(), 420); };
  document.getElementById("sec").onclick = () => { snd("close"); close(); };
}

on("card", (m) => {
  if (m.type === "nudge") nudge(m.nudge);
  else if (m.type === "claim") claim(m);
  else return;
  nc.classList.remove("show");
  void nc.offsetWidth;
  call("fit_card", { height: nc.offsetHeight + 24 });
  nc.classList.add("show");
  snd("open");
});
call("card_ready");
