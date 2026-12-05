// The full-screen breath between choosing a material and landing on it: in, out, then switch.
import "./style.css";
import { call, on } from "./api.js";
import { savedTheme, setTheme, snd } from "./fx.js";

setTheme(savedTheme());
const bw = document.getElementById("bw"), bt = document.getElementById("bt");
let timers = [], done = false;
function finish() {
  if (done) return;
  done = true;
  timers.forEach(clearTimeout);
  call("breath_done");
  bw.classList.add("out");
}
function start(m) {
  timers.forEach(clearTimeout);
  done = false;
  document.getElementById("next").textContent = m.title ? `${m.title} is next` : "";
  bt.textContent = "Breathe in";
  bw.classList.remove("go", "out");
  void bw.offsetWidth;
  bw.classList.add("go");
  snd("chime");
  timers = [setTimeout(() => { bt.textContent = "Breathe out"; }, 2500), setTimeout(finish, 5000)];
}
document.getElementById("skip").onclick = () => { snd("tap"); finish(); };
addEventListener("keydown", (e) => { if (e.key === "Escape") finish(); });
on("breath", start);
call("breath_ready");
