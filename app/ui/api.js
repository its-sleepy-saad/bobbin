// Talks to the Rust side. Outside the desktop app (plain `npm run dev` in a browser) it falls back to
// a small in-memory stand-in so the screens can be worked on without building the app.
const inTauri = !!window.__TAURI_INTERNALS__;
import * as core from "@tauri-apps/api/core";
import * as event from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

/** Title bar buttons and dragging. */
export const win = (what) => {
  if (!inTauri) return;
  const w = getCurrentWindow();
  if (what === "min") w.minimize();
  else if (what === "max") w.toggleMaximize();
  else if (what === "close") w.close();
  else if (what === "drag") w.startDragging();
};

export const call = (cmd, args = {}) => (inTauri ? core.invoke(cmd, args) : mock(cmd, args));
export const on = (name, fn) => (inTauri ? event.listen(name, (e) => fn(e.payload)) : (mockListeners[name] = fn));

// ---------- Browser stand-in ----------
const mockListeners = (window.__mock = {});
const nowMin = () => Math.floor(Date.now() / 60000);
const M = {
  screen: "onboarding", tasks: [], current: null, plan_start: null, free_day: false, energy: "ok",
  stats: { on_plan_min: 0, drift_min: 0, switches: 0, came_back: [], xp: 140, level: 3, area_xp: { Academics: 340, Coding: 210, Work: 120 } },
  segments: [], profile: { attention: 25, max_drift: 90, zone_idle: 12, sleep: 90, wake: 450, best_nudge: "reflect", nights: 0 }, sparks: [], unsorted: [],
  browser: false, token: "K7Q2M9XD", quiet_days: false, paused: false, settings: { onboarded: false, subs: [], shorts: {} },
};
let seq = 1;
// The preview page starts mid-day with a few tasks.
if (window.BOBBIN_DEMO) {
  document.documentElement.classList.add("demo");
  const n = nowMin();
  Object.assign(M, { screen: window.BOBBIN_SCREEN || "day", plan_start: window.BOBBIN_SCREEN === "morning" ? null : n - 70, current: "t2", browser: true, settings: { onboarded: true, areas: ["Studies", "ECA", "Health"], subs: ["Studies|Lectures", "Studies|Revision", "ECA|Olympiad prep", "Health|Workout"], shorts: {} },
    stats: { on_plan_min: 52, drift_min: 6, switches: 2, came_back: [n - 31], xp: 120, level: 4, area_xp: { Studies: 340, "Olympiad prep": 210, Health: 90 } },
    segments: [{ t0: n - 70, t1: n - 38, state: "on" }, { t0: n - 38, t1: n - 32, state: "drift" }, { t0: n - 32, t1: n + 1, state: "on" }] });
  M.tasks = [
    { id: "t1", title: "IAIO Prep", kind: "deep", mins: 50, area: "ECA", main: true, done: true, resources: [], tags: [], on_plan_min: 40, start: n - 130 },
    { id: "t2", title: "Biology CQ", kind: "deep", mins: 90, area: "Studies", main: false, done: false, tags: [], on_plan_min: 30, start: n - 70, resources: [{ type: "video", url: "https://www.youtube.com/watch?v=x", title: "Cell division one shot", pos: 1312, dur: 4120 }, { type: "pdf", path: "C:/Notes/bio-ch3.pdf", title: "Chapter 3 notes", page: 14 }] },
    { id: "t3", title: "Workout", kind: "anchor", mins: 50, area: "Health", main: false, done: false, resources: [], tags: [], on_plan_min: 0, start: n + 30 },
  ];
  seq = 4;
}
function snap() { return { ...M, now: nowMin(), offset: -new Date().getTimezoneOffset(), tod: new Date().getHours() * 60 + new Date().getMinutes(), day: new Date().toISOString().slice(0, 10) }; }
function layout() { let t = M.plan_start; M.tasks.sort((a, b) => b.main - a.main); if (t) for (const x of M.tasks) { x.start = t; t += x.mins + 10; } }
async function mock(cmd, a) {
  switch (cmd) {
    case "state": break;
    case "onboard": M.settings.onboarded = true; M.settings.subs = a.subs || []; M.screen = "morning"; if (!a.skipQuiet) M.quiet_days = true; break;
    case "add_task": M.tasks.push({ id: "t" + seq++, title: a.title, kind: a.kind, mins: a.mins, area: a.area, main: !M.tasks.length, done: false, resources: [], tags: [], on_plan_min: 0 }); layout(); break;
    case "remove_task": M.tasks = M.tasks.filter((t) => t.id !== a.id); layout(); break;
    case "set_done": { const t = M.tasks.find((x) => x.id === a.id); if (t && t.done !== a.done) { t.done = a.done; if (a.done) { M.stats.xp += 20; if (M.stats.xp >= 200) { M.stats.xp -= 200; M.stats.level++; } return 20; } } return 0; }
    case "set_main": M.tasks.forEach((t) => (t.main = t.id === a.id)); layout(); break;
    case "set_mins": M.tasks.find((t) => t.id === a.id).mins = a.mins; layout(); break;
    case "start_task": if (!M.plan_start) M.plan_start = nowMin(); M.current = a.id; M.screen = "day"; layout(); break;
    case "same_as_yesterday": break;
    case "free_day": M.free_day = true; M.plan_start = nowMin(); M.screen = "day"; break;
    case "new_day": M.tasks = M.tasks.filter((t) => !t.done && (t.kind === "deep" || t.kind === "small")); M.plan_start = null; M.screen = "morning"; break;
    case "search": return a.q ? [{ kind: "YouTube", name: a.q, detail: "Pick a video", pick: "https://www.youtube.com/results?search_query=" + encodeURIComponent(a.q) }, { kind: "Google", name: a.q, detail: "Pick a page", pick: "https://www.google.com/search?q=" + encodeURIComponent(a.q) }, { kind: "Recent", name: "Rotational Motion, Lecture 3", detail: "youtube.com", resource: { type: "video", url: "https://www.youtube.com/watch?v=phys3", title: "Rotational Motion", pos: 0, dur: 0 } }, { kind: "App", name: "Visual Studio Code", detail: "Open the app", resource: { type: "app", exe: "code", title: "VS Code", arg: "" } }] : [];
    case "attach": { const t = M.tasks.find((x) => x.id === a.id); if (t) t.resources.push(a.resource); break; }
    case "configure": Object.assign(M.profile, a.values.attention ? { attention: a.values.attention } : {}, a.values.max_drift ? { max_drift: a.values.max_drift } : {}); if (a.values.shorts) M.settings.shorts = { ...(M.settings.shorts || {}), ...a.values.shorts }; break;
    case "end_day": M.screen = "evening"; break;
    case "app_version": return "1.2.0";
    case "check_update": setTimeout(() => mockListeners.update && mockListeners.update({ version: "1.3.0" }), 400); return { current: "1.2.0" };
    case "open_picker": {
      const { openMockPicker } = await import("./mockpicker.js");
      openMockPicker({ url: a.url, anchor: window.__pickAnchor, onPick: (title) => {
        const t = M.tasks.find((x) => x.id === a.task);
        if (t) t.resources.push({ type: "video", url: a.url, title, pos: 0, dur: 0 });
        mockListeners.picked && mockListeners.picked({ task: a.task, title });
      } });
      return null;
    }
    case "app_list": { const mk = (g, k, n, d = "") => ({ group: g, kind: k, name: n, detail: d, resource: { type: "app", exe: "C:/" + n + ".lnk", title: n, arg: "" } }); return [mk("For PDFs", "PDF", "SumatraPDF", "Your default PDF reader"), mk("You use most", "App", "Visual Studio Code"), mk("You use most", "App", "Obsidian"), mk("Popular", "App", "Word"), mk("Popular", "App", "Notion"), mk("Popular", "App", "GeoGebra Classic"), mk("All apps", "App", "Adobe Photoshop 2020"), mk("All apps", "App", "Avro Keyboard"), mk("All apps", "App", "Brave")].filter((r) => r.name.toLowerCase().includes((a.q || "").toLowerCase())); }
    case "browse_app": return null;
    case "remove_material": { const t = M.tasks.find((x) => x.id === a.task); if (t) t.resources.splice(a.i, 1); break; }
    case "sort": M.unsorted = M.unsorted.filter((x) => x[0] !== a.item); break;
    default: break;
  }
  if (M.settings.onboarded && M.screen === "onboarding") M.screen = "morning";
  return snap();
}
