// Bobbin extension: the bridge between the browser and the Bobbin app.
// Talks to the app over a localhost WebSocket, forwards what's on screen, applies quiet mode,
// shows nudges in the page and opens resume points.
import { cssFor } from "./rules.js";

const PORT = 47821;
let ws = null;
let connected = false;
let paired = false;
let queue = [];
let quietMode = "off";
let hasToken = false;
// The service worker sleeps; keep the last quiet mode so pages stay quiet after it wakes.
const ready = chrome.storage.local.get(["quietMode", "token"]).then((v) => { quietMode = v.quietMode || "off"; hasToken = !!v.token; });
function setQuiet(mode) {
  quietMode = mode || "off";
  chrome.storage.local.set({ quietMode });
  broadcastQuiet();
}
let preloaded = new Map(); // resume key -> tabId
let lastActivity = null;
let videoTab = null; // the tab that last reported a video
let askTab = null;   // the tab showing "Is this for …?"
let nudgeTab = null; // the tab showing a nudge
let backoff = 1000;

const log = (...a) => console.debug("[bobbin]", ...a);

// The Bobbin app hands its code to the extension directly (native messaging), so nobody has to type it.
// Only this extension's ID is allowed to ask. Typing the code in the popup still works as a fallback.
function askApp() {
  return new Promise((res) => {
    try {
      chrome.runtime.sendNativeMessage("app.bobbin.host", { type: "token" }, (r) => {
        if (chrome.runtime.lastError || !r || !r.token) return res("");
        res(r.token);
      });
    } catch { res(""); }
  });
}
async function token(fresh = false) {
  const { token } = await chrome.storage.local.get("token");
  if (token && !fresh) return token;
  const t = await askApp();
  if (t) { await chrome.storage.local.set({ token: t }); hasToken = true; return t; }
  return token || "";
}
let refetched = false;

function send(msg) {
  if (ws && ws.readyState === WebSocket.OPEN && paired) ws.send(JSON.stringify(msg));
  else {
    queue.push(msg);
    if (queue.length > 200) queue = queue.slice(-200);
  }
}

async function connect() {
  if (ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) return;
  const t = await token();
  try {
    ws = new WebSocket(`ws://127.0.0.1:${PORT}/ext`);
  } catch (e) {
    scheduleReconnect();
    return;
  }
  ws.onopen = () => {
    connected = true;
    backoff = 1000;
    ws.send(JSON.stringify({ type: "hello", token: t, version: chrome.runtime.getManifest().version }));
  };
  ws.onmessage = (e) => {
    let m;
    try { m = JSON.parse(e.data); } catch { return; }
    handle(m);
  };
  ws.onclose = () => {
    connected = false;
    paired = false;
    setBadge();
    scheduleReconnect();
  };
  ws.onerror = () => {};
}

function scheduleReconnect() {
  setTimeout(connect, backoff);
  backoff = Math.min(backoff * 2, 30000);
}

function setBadge() {
  chrome.action.setBadgeText({ text: paired ? "" : "off" });
  chrome.action.setBadgeBackgroundColor({ color: "#ee735d" });
}

// Keep the service worker and the socket alive (Chrome suspends idle workers after 30 s).
chrome.alarms.create("keepalive", { periodInMinutes: 0.4 });
chrome.alarms.onAlarm.addListener(() => {
  if (ws && ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify({ type: "ping" }));
  else connect();
  reportActive();
});

async function activeTab() {
  const [t] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
  return t;
}

async function toTab(tabId, msg) {
  try { return await chrome.tabs.sendMessage(tabId, msg); } catch { return null; }
}

async function broadcastQuiet() {
  const tabs = await chrome.tabs.query({ url: ["http://*/*", "https://*/*"] });
  for (const t of tabs) {
    const host = new URL(t.url).hostname.replace(/^(www|m)\./, "");
    toTab(t.id, { type: "quiet", mode: quietMode, css: cssFor(host, quietMode, hasToken) });
  }
}

// Build the exact URL for a resume point.
function resumeUrl(r) {
  if (r.type === "video") {
    const u = new URL(r.url);
    const s = Math.max(0, Math.floor(r.pos || 0));
    if (u.hostname.includes("youtube.com") || u.hostname === "youtu.be") u.searchParams.set("t", s + "s");
    return { url: u.toString(), seek: s };
  }
  if (r.type === "web") {
    return { url: r.anchor ? r.url.split("#")[0] + "#:~:text=" + encodeURIComponent(r.anchor) : r.url };
  }
  if (r.type === "pdf" && /^https?:/.test(r.path)) return { url: r.path.split("#")[0] + "#page=" + (r.page || 1) };
  return null;
}

const keyOf = (r) => (r.url || r.path || r.title);

// The same material, ignoring the time stamp and other noise: a YouTube video by its id, a page by its address.
function sameKey(url) {
  try {
    const u = new URL(url);
    const host = u.hostname.replace(/^(www|m)\./, "");
    if (host === "youtu.be") return "yt:" + u.pathname.slice(1);
    if (host.endsWith("youtube.com")) {
      const id = u.searchParams.get("v") || (u.pathname.match(/^\/(?:shorts|live|embed)\/([\w-]+)/) || [])[1];
      if (id) return "yt:" + id;
    }
    return host + u.pathname.replace(/\/$/, "") + (u.search || "");
  } catch { return url; }
}
async function findOpen(r, skip) {
  const want = sameKey(r.url || r.path || "");
  if (!want) return null;
  const tabs = await chrome.tabs.query({});
  // Prefer a tab in the window used last.
  const hits = tabs.filter((t) => t.id !== skip && t.url && sameKey(t.url) === want);
  return hits.find((t) => t.active) || hits[0] || null;
}

async function openResume(r, background) {
  const target = resumeUrl(r);
  if (!target) return false;
  const key = keyOf(r);
  let tabId = preloaded.get(key);
  if (tabId) {
    try {
      const t = await chrome.tabs.get(tabId);
      if (!background) {
        await chrome.tabs.update(t.id, { active: true });
        await chrome.windows.update(t.windowId, { focused: true });
        if (target.seek != null) toTab(t.id, { type: "seek", to: target.seek, play: true });
      }
      return true;
    } catch { preloaded.delete(key); }
  }
  // Already open in some tab? Use that one instead of opening a copy.
  const mine = await findOpen(r, tabId);
  if (mine) {
    if (!background) {
      await chrome.tabs.update(mine.id, { active: true });
      await chrome.windows.update(mine.windowId, { focused: true });
      if (target.seek != null) toTab(mine.id, { type: "seek", to: target.seek, play: true, ifFar: true });
    }
    return true;
  }
  const t = await chrome.tabs.create({ url: target.url, active: !background });
  if (background) preloaded.set(key, t.id);
  else {
    await chrome.windows.update(t.windowId, { focused: true });
    preloaded.delete(key);
  }
  return true;
}

async function handle(m) {
  switch (m.type) {
    case "welcome":
      // The app ships its own copy of the extension; when that copy is newer, reload from disk to pick it up.
      if (m.ext_version && m.ext_version !== chrome.runtime.getManifest().version && chrome.runtime.getManifest().update_url === undefined) {
        // Once per new version, so a copy loaded from some other folder can't loop.
        chrome.storage.local.get("reloadedFor").then(({ reloadedFor }) => {
          if (reloadedFor !== m.ext_version) chrome.storage.local.set({ reloadedFor: m.ext_version }).then(() => setTimeout(() => chrome.runtime.reload(), 500));
        });
      }
      refetched = false;
      paired = true;
      setBadge();
      for (const q of queue.splice(0)) ws.send(JSON.stringify(q));
      hasToken = true;
      setQuiet(m.quiet);
      reportActive();
      break;
    case "denied":
      paired = false;
      setBadge();
      // The saved code is old (a reinstall makes a new one): ask the app once for the current code.
      if (!refetched) { refetched = true; const t = await token(true); if (t) { try { ws.close(); } catch {} } }
      break;
    case "quiet":
      setQuiet(m.mode);
      break;
    case "nudge":
    case "ask":
    case "claim": {
      const t = await activeTab();
      const ok = t && /^https?:/.test(t.url || "") ? await toTab(t.id, m) : null;
      if (ok && m.type === "ask") askTab = t.id;
      if (ok && m.type === "nudge") nudgeTab = t.id;
      if (!ok) send({ type: "undeliverable", id: m.nudge?.id || m.task || "" });
      break;
    }
    case "switch_back": {
      // "No, switch": bring up the material (usually already open in the background), then close the drift tab.
      const from = askTab ?? (await activeTab())?.id;
      if (m.resource) await openResume(m.resource, false);
      if (from != null && ![...preloaded.values()].includes(from)) { try { await chrome.tabs.remove(from); } catch {} }
      askTab = null;
      break;
    }
    case "close_drift": {
      // Switch closes the tab you drifted in, unless it now holds the material itself.
      const id = nudgeTab ?? askTab;
      nudgeTab = null; askTab = null;
      if (id == null || [...preloaded.values()].includes(id)) break;
      try {
        const t = await chrome.tabs.get(id);
        const want = m.resource ? sameKey(m.resource.url || m.resource.path || "") : "";
        if (!want || sameKey(t.url || "") !== want) await chrome.tabs.remove(id);
      } catch {}
      break;
    }
    case "drop_preload":
      for (const id of preloaded.values()) { try { await chrome.tabs.remove(id); } catch {} }
      preloaded.clear();
      break;
    case "rewind":
    case "pause": {
      const [act] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
      const id = videoTab ?? act?.id;
      if (id != null) toTab(id, { type: m.type, secs: m.secs });
      break;
    }
    case "close":
      for (const t of await chrome.tabs.query({})) toTab(t.id, { type: "close" });
      break;
    case "breath": {
      const t = await activeTab();
      if (t) toTab(t.id, m);
      break;
    }
    case "open":
      openResume(m.resource, !!m.background);
      break;
  }
}

// Messages from content scripts.
chrome.runtime.onMessage.addListener((m, sender, reply) => {
  const tab = sender.tab;
  if (m.type === "quiet?") {
    const host = new URL(tab.url).hostname.replace(/^(www|m)\./, "");
    ready.then(() => reply({ mode: quietMode, css: cssFor(host, quietMode, hasToken) }));
    return true;
  }
  if (m.type === "activity" && m.video && tab) videoTab = tab.id;
  if (m.type === "activity") {
    const isActive = tab && tab.active;
    if (isActive || m.away) {
      lastActivity = { ...m, tabId: tab.id };
      send({ type: "activity", source: "browser", url: m.url, title: m.title, video: m.video || null, away: !!m.away });
    }
    return;
  }
  if (m.type === "signal" || m.type === "nudge_response" || m.type === "ask_answer" || m.type === "claim_response" || m.type === "shown") {
    send(m);
    return;
  }
  if (m.type === "status?") {
    reply({ connected, paired });
    return;
  }
  if (m.type === "pair") {
    chrome.storage.local.set({ token: m.token.trim() }).then(() => {
      if (ws) try { ws.close(); } catch {}
      connect();
      reply({ ok: true });
    });
    return true;
  }
});

async function reportActive() {
  const t = await activeTab();
  if (t && /^https?:/.test(t.url || "")) toTab(t.id, { type: "report" });
  else if (t) send({ type: "activity", source: "browser", url: t.url || "", title: t.title || "", video: null, away: false });
}

// Chrome itself says which tab is in front, so Bobbin knows even when a page's script is missing.
async function reportTab() {
  const t = await activeTab();
  if (t) send({ type: "tab", url: t.url || "", title: t.title || "" });
}
chrome.tabs.onActivated.addListener(() => { send({ type: "signal", signal: { type: "natural_break" } }); reportTab(); reportActive(); });
chrome.windows.onFocusChanged.addListener(() => { reportTab(); reportActive(); });
chrome.tabs.onUpdated.addListener((id, info, tab) => { if (tab.active && (info.url || info.title)) reportTab(); });
chrome.tabs.onRemoved.addListener((id) => {
  for (const [k, v] of preloaded) if (v === id) preloaded.delete(k);
  if (id === nudgeTab) { nudgeTab = null; send({ type: "nudge_tab_closed" }); }
  if (id === askTab) askTab = null;
});

// Tabs opened before the extension was installed or updated have no Bobbin script yet: add it.
async function injectAll() {
  for (const t of await chrome.tabs.query({ url: ["http://*/*", "https://*/*"] })) {
    try { await chrome.scripting.executeScript({ target: { tabId: t.id }, files: ["content/bobbin.js"] }); } catch {}
  }
}
chrome.runtime.onInstalled.addListener(injectAll);
chrome.runtime.onStartup.addListener(injectAll);

setBadge();
connect();
