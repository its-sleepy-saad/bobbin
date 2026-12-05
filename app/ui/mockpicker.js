// Browser-only stand-in for the picker popover, used by the preview. In the app the panel holds the real results page.
import { ICON, esc, snd } from "./fx.js";

const css = `
.pk{position:fixed;z-index:80;width:min(500px,calc(100vw - 32px));display:flex;flex-direction:column;background:var(--card);border-radius:20px;box-shadow:0 0 0 1px var(--line),0 12px 24px rgba(0,0,0,.14),0 32px 64px rgba(0,0,0,.18);transform-origin:right center;opacity:0;transform:scale(.96) translateX(8px);transition:opacity .2s ease,transform .24s cubic-bezier(.32,.72,0,1)}
.pk.show{opacity:1;transform:none}
.pk::after{content:"";position:absolute;right:-7px;top:var(--ay,50%);width:14px;height:14px;margin-top:-7px;background:var(--card);transform:rotate(45deg);box-shadow:1px -1px 0 var(--line)}
.pkh{display:flex;align-items:center;gap:12px;padding:12px 12px 12px 14px;border-bottom:1px solid var(--line)}
.pkh .si{width:34px;height:34px;border-radius:50%;background:var(--plan);color:#1b1b1d;display:grid;place-items:center;flex:none}.pkh .si svg{width:17px;height:17px}
.pkh b{flex:1;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.pkh .st{font-size:13px;color:var(--sec);background:var(--raise);border-radius:999px;padding:3px 10px}
.pkb{overflow:auto;padding:6px;overscroll-behavior:contain;border-radius:0 0 20px 20px}
.vr{display:grid;grid-template-columns:168px minmax(0,1fr);gap:12px;padding:8px;border-radius:14px;cursor:pointer;position:relative;transition:background-color .15s ease,transform .15s cubic-bezier(.32,.72,0,1)}
.vr:hover{background:var(--raise)}
.vr:active{transform:scale(.98)}
.th{position:relative;aspect-ratio:16/9;border-radius:10px;overflow:hidden}
.th::before{content:"";position:absolute;inset:0;background:radial-gradient(circle at 30% 30%,rgba(255,255,255,.35),transparent 60%)}
.th i{position:absolute;right:6px;bottom:6px;font:600 12px Barlow,sans-serif;font-style:normal;background:rgba(0,0,0,.75);color:#fff;border-radius:6px;padding:1px 6px}
.th svg{position:absolute;left:50%;top:50%;width:30px;height:30px;margin:-15px 0 0 -15px;color:rgba(255,255,255,.9)}
.vr .t{font-weight:600;line-height:1.3;display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden}
.vr small{display:block;color:var(--sec);font-size:13px;margin-top:4px}
.vr .ad{position:absolute;right:10px;bottom:10px;width:30px;height:30px;border-radius:50%;background:var(--plan);color:#1b1b1d;display:grid;place-items:center;opacity:0;transform:scale(.8);transition:opacity .15s ease,transform .2s cubic-bezier(.34,1.56,.64,1)}
.vr .ad svg{width:16px;height:16px}
.vr:hover .ad{opacity:1;transform:none}
.vr.got{background:color-mix(in srgb,var(--plan) 22%,transparent)}
.vr.got .ad{opacity:1;transform:none}
.wr{padding:10px 12px;border-radius:14px;cursor:pointer;transition:background-color .15s ease}
.wr:hover{background:var(--raise)}
.wr small{display:block;color:var(--sec);font-size:13px}
.wr b{display:block;color:var(--plant);font-weight:600;margin:2px 0}
.wr p{margin:0;color:var(--sec);font-size:14px;line-height:1.4}
`;
let style = null, el = null;
const grads = [["#8b8ef6", "#4448c6"], ["#f2806e", "#c2412d"], ["#f5c26b", "#d98a1c"], ["#6fc3b2", "#2e7d6f"], ["#b48cf2", "#6b3fc4"], ["#7aa8f7", "#2f5fc2"]];
const ch = ["Study Hall", "Bio with Rafi", "One Shot Academy", "The Notes Desk", "Exam Mode", "Quick Revise"];

export function openMockPicker({ url, anchor, onPick }) {
  if (!style) { style = document.createElement("style"); style.textContent = css; document.head.appendChild(style); }
  closeMockPicker(true);
  const yt = url.includes("youtube.com");
  const q = decodeURIComponent((url.split(yt ? "search_query=" : "q=")[1] || "").replace(/\+/g, " "));
  const vids = [
    [`${q}: full chapter in one video`, 0, "2:14:08", "312K views · 4 months ago"],
    [`${q} | all board questions solved`, 1, "1:48:32", "98K views · 1 year ago"],
    [`${q} crash course`, 2, "58:21", "51K views · 3 weeks ago"],
    [`${q}: the 20 questions that come every year`, 3, "36:44", "220K views · 8 months ago"],
    [`${q}, explained slowly`, 4, "1:05:10", "17K views · 2 months ago"],
    [`${q} last-night revision`, 5, "24:02", "406K views · 1 year ago"],
  ];
  const webs = [
    [`${q} — complete notes`, "notesdesk.example", "Every topic in the chapter with solved creative questions and diagrams."],
    [`${q}: practice set with answers`, "practicehub.example", "Forty board-style questions, sorted from easy to hard."],
    [`${q} summary sheet`, "studyhall.example", "One page you can revise from the night before."],
  ];
  el = document.createElement("div");
  el.className = "pk";
  el.innerHTML = `<div class="pkh"><span class="si">${ICON.search}</span><b>${esc(q)}</b><span class="st">${yt ? "YouTube" : "Google"}</span><button class="ib" aria-label="Close">${ICON.x}</button></div>
    <div class="pkb">${yt ? vids.map(([t, g, d, m], i) => `<div class="vr" data-i="${i}"><div class="th" style="background:linear-gradient(135deg,${grads[g][0]},${grads[g][1]})">${ICON.play}<i>${d}</i></div><div><div class="t">${esc(t)}</div><small>${ch[i]}</small><small>${m}</small></div><span class="ad">${ICON.plus}</span></div>`).join("")
      : webs.map(([t, h, p], i) => `<div class="wr" data-i="${i}"><small>${h}</small><b>${esc(t)}</b><p>${p}</p></div>`).join("")}</div>`;
  document.body.appendChild(el);
  // Sit beside the material card, the notch pointing at the Pick button.
  const card = anchor?.closest(".card")?.getBoundingClientRect() || { left: innerWidth - 40, top: 80 };
  const ar = anchor?.getBoundingClientRect() || { top: innerHeight / 2, height: 0 };
  const h = Math.min(660, innerHeight - 64);
  el.style.height = h + "px";
  const right = Math.max(16, innerWidth - card.left + 14);
  const ay = ar.top + ar.height / 2;
  const top = Math.max(52, Math.min(innerHeight - h - 12, ay - h / 2));
  el.style.right = right + "px";
  el.style.top = top + "px";
  el.style.setProperty("--ay", ay - top + "px");
  requestAnimationFrame(() => requestAnimationFrame(() => el.classList.add("show")));
  snd("open");
  el.querySelector(".ib").onclick = () => closeMockPicker();
  el.querySelectorAll("[data-i]").forEach((r) => (r.onclick = () => {
    const i = +r.dataset.i, title = yt ? vids[i][0] : webs[i][0];
    r.classList.add("got");
    if (r.querySelector(".ad")) r.querySelector(".ad").innerHTML = ICON.check;
    setTimeout(() => { closeMockPicker(true); onPick(title); }, 260);
  }));
  setTimeout(() => { addEventListener("pointerdown", outside, true); addEventListener("keydown", esc_, true); });
}
const outside = (e) => { if (el && !el.contains(e.target)) closeMockPicker(); };
const esc_ = (e) => { if (e.key === "Escape") closeMockPicker(); };
export function closeMockPicker(quiet) {
  removeEventListener("pointerdown", outside, true);
  removeEventListener("keydown", esc_, true);
  if (!el) return;
  const old = el; el = null;
  old.classList.remove("show");
  if (!quiet) snd("close");
  setTimeout(() => old.remove(), 240);
}
