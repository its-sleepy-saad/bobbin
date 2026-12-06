// Bobbin content script: reports what this page is doing, applies quiet mode,
// and shows Bobbin's nudges, questions and claim cards inside the page.
(() => {
  if (window.__bobbin) return;
  window.__bobbin = true;

  const host = location.hostname.replace(/^(www|m)\./, "");
  const isYT = host.endsWith("youtube.com");
  const FEEDS = ["facebook.com", "instagram.com", "reddit.com", "x.com", "twitter.com", "tiktok.com"];
  const isFeedHost = FEEDS.some((f) => host === f || host.endsWith("." + f));
  const isFeedUrl = () => isFeedHost || (isYT && location.pathname.startsWith("/shorts"));

  const send = (m) => { try { chrome.runtime.sendMessage(m); } catch {} };
  const signal = (type, extra) => send({ type: "signal", signal: Object.assign({ type }, extra || {}) });

  // ---------- Quiet mode ----------
  let quietStyle = null;
  function applyQuiet(css) {
    if (!quietStyle) {
      quietStyle = document.createElement("style");
      quietStyle.id = "bobbin-quiet";
      (document.head || document.documentElement).appendChild(quietStyle);
    }
    quietStyle.textContent = css || "";
  }
  chrome.runtime.sendMessage({ type: "quiet?" }, (r) => { if (r) applyQuiet(r.css); });

  // ---------- Video ----------
  let video = null;
  const vid = () => {
    if (!isYT) return location.href;
    const u = new URL(location.href);
    return u.searchParams.get("v") || (location.pathname.startsWith("/shorts/") ? location.pathname.split("/")[2] : "");
  };
  function videoState() {
    if (!video || !video.isConnected || !(video.duration > 0)) return null;
    return { id: vid(), pos: video.currentTime, dur: video.duration, playing: !video.paused && !video.ended, rate: video.playbackRate };
  }
  let lastTime = 0;
  function hookVideo(v) {
    if (v === video) return;
    video = v;
    lastTime = v.currentTime;
    v.addEventListener("pause", () => { if (!v.ended) signal("engaged"); report(); });
    v.addEventListener("play", report);
    v.addEventListener("seeked", () => {
      if (v.currentTime < lastTime - 3) signal("engaged");
      else if (v.currentTime > lastTime + 15) signal("zone_hint");
      lastTime = v.currentTime;
    });
    v.addEventListener("timeupdate", () => { if (Math.abs(v.currentTime - lastTime) < 2) lastTime = v.currentTime; });
    v.addEventListener("ratechange", () => { if (v.playbackRate > 1.25) signal("zone_hint"); });
    v.addEventListener("ended", () => { signal("video_ended", { id: vid() }); signal("natural_break"); report(); });
  }
  setInterval(() => {
    const v = document.querySelector("video");
    if (v && !(isYT && location.pathname.startsWith("/shorts"))) hookVideo(v);
  }, 1500);

  // ---------- Activity reporting ----------
  function report() {
    const away = document.visibilityState === "hidden" && !!(videoState() && videoState().playing);
    send({ type: "activity", url: location.href, title: document.title, video: isFeedUrl() ? null : videoState(), away });
  }
  document.addEventListener("visibilitychange", report);
  setInterval(report, 20000);

  // ---------- Feeds: dwell per item ----------
  let lastHref = location.href, itemStart = performance.now(), scrolled = 0;
  const topicOf = () => {
    const tag = (document.title.match(/#(\w+)/) || [])[1];
    return (tag || document.title.split(/[|\-–]/)[0].trim().split(/\s+/).slice(0, 2).join(" ") || host).toLowerCase();
  };
  function feedItem() {
    const now = performance.now();
    const dwell = (now - itemStart) / 1000;
    itemStart = now;
    if (dwell > 0.6) signal("feed_item", { dwell: Math.min(dwell, 300), topic: topicOf() });
  }
  setInterval(() => {
    if (location.href !== lastHref) {
      const wasFeed = isFeedUrl();
      lastHref = location.href;
      if (wasFeed || isFeedUrl()) feedItem();
      else signal("natural_break");
      video = null;
      report();
    }
  }, 700);
  // Scrolling feeds: roughly one item per 600 px scrolled.
  let lastY = scrollY;
  addEventListener("scroll", () => {
    const dy = scrollY - lastY;
    lastY = scrollY;
    if (dy < -200 && !isFeedUrl()) signal("engaged");
    if (!isFeedHost) return;
    scrolled += Math.abs(dy);
    if (scrolled > 600) { scrolled = 0; feedItem(); }
  }, { passive: true });
  // Searching, commenting, saving inside a feed counts as active use.
  addEventListener("keydown", (e) => {
    if (!isFeedUrl()) return;
    const t = e.target;
    if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.isContentEditable)) signal("active_action");
  }, true);
  addEventListener("copy", () => signal("engaged"));

  // ---------- In-page UI (shadow DOM so the site can't restyle it) ----------
  let root = null, shadow = null;
  const COLORS = { plan: "#8b8ef6", coral: "#f2806e", fun: "#f5c26b" };
  function ui() {
    if (root && root.isConnected) return shadow;
    root = document.createElement("bobbin-ui");
    root.style.cssText = "all:initial;position:fixed;z-index:2147483647;inset:auto 0 0 auto;";
    shadow = root.attachShadow({ mode: "open" });
    shadow.innerHTML = `<style>
      :host{all:initial}
      *{box-sizing:border-box;font-family:Barlow,"Segoe UI",system-ui,sans-serif}
      .card{position:fixed;right:20px;bottom:20px;width:380px;max-width:calc(100vw - 40px);background:#1f1f22;color:#f2f1ee;border-radius:18px;padding:16px;
        box-shadow:0 0 0 1px rgba(255,255,255,.08),0 12px 32px rgba(0,0,0,.35);opacity:0;transform:translateY(12px) scale(.98);transition:opacity .22s cubic-bezier(.32,.72,0,1),transform .26s cubic-bezier(.32,.72,0,1)}
      .card.show{opacity:1;transform:none}
      .kind{display:inline-block;font-size:12px;font-weight:600;border-radius:999px;padding:2px 10px;color:#1b1b1d}
      h3{font-family:"Barlow Condensed","Arial Narrow","Segoe UI",sans-serif;font-weight:700;text-transform:uppercase;font-size:26px;line-height:1.05;margin:10px 0 4px}
      p{margin:0 0 14px;color:#aeada9;font-size:15px;line-height:1.4}
      .row{display:flex;gap:8px;align-items:center}
      button{border:0;border-radius:999px;font:inherit;font-size:15px;cursor:pointer;min-height:44px;padding:0 16px;transition:transform .15s cubic-bezier(.32,.72,0,1)}
      button:active{transform:scale(.96)}
      .pri{flex:1;display:flex;align-items:center;justify-content:space-between;gap:10px;background:#f2f1ee;color:#1b1b1d;font-weight:600;padding:0 5px 0 18px}
      .pri .ic{width:34px;height:34px;border-radius:50%;background:#f2806e;display:grid;place-items:center;flex:none;transition:transform .25s cubic-bezier(.34,1.56,.64,1)}
      .pri .ic svg{width:17px;height:17px}
      .pri:hover .ic{transform:translateX(2px)}
      .sec{background:#2a2a2e;color:#f2f1ee}
      input{width:100%;font-size:16px;padding:10px 12px;border-radius:10px;border:1px solid rgba(255,255,255,.12);background:#161618;color:#f2f1ee;margin-bottom:12px}
      .ask{position:fixed;left:50%;top:18px;width:min(580px,calc(100vw - 32px));transform:translate(-50%,-150%);background:#1f1f22;color:#f2f1ee;border-radius:999px;padding:7px 7px 7px 26px;display:flex;gap:10px;align-items:center;box-shadow:0 0 0 1px rgba(255,255,255,.08),0 12px 32px rgba(0,0,0,.35);transition:transform .34s cubic-bezier(.34,1.3,.64,1)}
      .ask.show{transform:translate(-50%,0)}
      .ask span{flex:1;font-family:"Barlow Condensed","Arial Narrow","Segoe UI",sans-serif;font-weight:700;text-transform:uppercase;font-size:24px;line-height:1.1;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
      .ask .yes{min-height:38px;font-size:14px;padding:0 14px;background:#2a2a2e;color:#aeada9}
      .ask .no{display:flex;align-items:center;gap:10px;min-height:48px;padding:0 6px 0 20px;background:#f2f1ee;color:#1b1b1d;font-weight:600;font-size:16px}
      .ask .no .ic{width:36px;height:36px;border-radius:50%;background:#f2806e;display:grid;place-items:center;transition:transform .25s cubic-bezier(.34,1.56,.64,1)}
      .ask .no .ic svg{width:18px;height:18px}
      .ask .no:hover .ic{transform:translateX(2px)}
      .ask button:active{transform:scale(.93);transition-duration:.08s}
      .breath{position:fixed;inset:0;background:#8b8ef6;color:#1b1b1d;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:20px;font-size:18px;font-weight:600;opacity:0;transition:opacity .22s}
      .breath.show{opacity:1}
      .breath i{width:80px;height:80px;border-radius:50%;border:2px solid #1b1b1d;background:rgba(27,27,29,.1);animation:br 5s cubic-bezier(.65,0,.35,1) forwards;margin-bottom:30px}
      @keyframes br{50%{transform:scale(1.9)}100%{transform:scale(1)}}
      .sp{position:fixed;pointer-events:none;border-radius:2px}
      .card.hot{padding:0;display:flex;overflow:hidden;width:440px}
      .blk{width:176px;flex:none;box-sizing:border-box;background:#ff5240;color:#1b1b1d;padding:16px 16px 14px;display:flex;flex-direction:column;justify-content:space-between;gap:18px}
      .blk i{width:10px;height:10px;border-radius:50%;background:#1b1b1d;animation:rec 1s steps(2) infinite}
      @keyframes rec{50%{opacity:.2}}
      .blk b{display:block;font-family:"Barlow Condensed","Arial Narrow","Segoe UI",sans-serif;font-weight:700;font-size:64px;line-height:.88;font-variant-numeric:tabular-nums}
      .blk span{font-family:"Barlow Condensed","Arial Narrow","Segoe UI",sans-serif;font-weight:700;font-size:20px;text-transform:uppercase}
      .acts{flex:1;min-width:0;padding:14px;display:flex;flex-direction:column;justify-content:center;gap:8px}
      .acts .pri{width:100%;flex:none;min-height:48px}
      .acts .pri .lb{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
      .acts .sec{min-height:40px;font-size:14px;color:#aeada9}
      .breath small{font-size:15px;font-weight:500;opacity:.7}
      /* 3D: lit from above; pressing flips the light and lowers the key */
      .card,.ask{background:linear-gradient(180deg,#26262b,#1d1d21)!important;box-shadow:inset 0 1px 0 rgba(255,255,255,.09),inset 0 -2px 0 rgba(0,0,0,.3),0 0 0 1px rgba(0,0,0,.55),0 22px 44px -18px rgba(0,0,0,.8)!important}
      .pri,.ask .no{background:linear-gradient(180deg,#fbfaf7,#e1dfd9)!important;box-shadow:inset 0 1.5px 0 rgba(255,255,255,.7),inset 0 -3px 0 rgba(0,0,0,.2),0 1px 0 1px rgba(0,0,0,.5),0 8px 16px -8px rgba(0,0,0,.75)}
      .sec,.ask .yes{background:linear-gradient(180deg,#36363c,#27272c)!important;box-shadow:inset 0 1px 0 rgba(255,255,255,.13),inset 0 -2px 0 rgba(0,0,0,.35),0 1px 0 1px rgba(0,0,0,.5),0 6px 12px -8px rgba(0,0,0,.8)}
      .pri .ic,.ask .no .ic{background:linear-gradient(180deg,#f69886,#e86c58)!important;box-shadow:inset 0 1.5px 0 rgba(255,255,255,.45),inset 0 -2px 0 rgba(0,0,0,.18)}
      .pri,.sec,.ask .no,.ask .yes{transition:box-shadow .22s cubic-bezier(.65,0,.35,1),transform .22s cubic-bezier(.65,0,.35,1),filter .22s cubic-bezier(.65,0,.35,1)!important}
      .pri:active,.ask .no:active{transform:translateY(3px)!important;filter:brightness(.95);box-shadow:inset 0 -1.5px 0 rgba(255,255,255,.45),inset 0 4px 8px rgba(0,0,0,.35),0 1px 0 1px rgba(0,0,0,.5)}
      .sec:active,.ask .yes:active{transform:translateY(3px)!important;box-shadow:inset 0 -1px 0 rgba(255,255,255,.08),inset 0 3px 6px rgba(0,0,0,.45),0 1px 0 1px rgba(0,0,0,.5)}
      .blk{background:linear-gradient(180deg,#ff6a59,#f2402e)!important;box-shadow:inset 0 1.5px 0 rgba(255,255,255,.35),inset -1px 0 0 rgba(0,0,0,.15)}
    </style>`;
    (document.body || document.documentElement).appendChild(root);
    return shadow;
  }

  // Small synthesized sounds; they play from a button press, so the page allows audio.
  let ac = null;
  function sound(kind) {
    try { ac = ac || new AudioContext(); } catch { return; }
    if (ac.state !== "running") { ac.resume().then(() => playSound(kind)).catch(() => {}); return; }
    playSound(kind);
  }
  function playSound(kind) {
    try {
      const t = ac.currentTime + 0.01;
      const tone = (f, d, v, delay = 0, type = "triangle") => {
        const o = ac.createOscillator(), g = ac.createGain();
        o.type = type; o.frequency.value = f;
        g.gain.setValueAtTime(0, t + delay); g.gain.linearRampToValueAtTime(v, t + delay + 0.006); g.gain.exponentialRampToValueAtTime(0.0001, t + delay + d);
        o.connect(g).connect(ac.destination); o.start(t + delay); o.stop(t + delay + d + 0.03);
      };
      if (kind === "chime") { tone(660, 0.35, 0.05, 0, "sine"); tone(990, 0.4, 0.04, 0.08, "sine"); }
      if (kind === "done") { [523, 659, 784, 1047].forEach((f, i) => tone(f, 0.22, 0.05, i * 0.06)); tone(1568, 0.4, 0.03, 0.26, "sine"); }
      if (kind === "soft") tone(300, 0.11, 0.04, 0, "sine");
      if (kind === "tap") tone(720, 0.05, 0.035, 0, "sine");
      if (kind === "swoosh") { const n = ac.createBuffer(1, (ac.sampleRate * 0.2) | 0, ac.sampleRate), c = n.getChannelData(0); for (let i = 0; i < c.length; i++) c[i] = Math.random() * 2 - 1; const src = ac.createBufferSource(), bp = ac.createBiquadFilter(), g = ac.createGain(); src.buffer = n; bp.type = "bandpass"; bp.frequency.setValueAtTime(600, t); bp.frequency.exponentialRampToValueAtTime(1800, t + 0.2); g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(0.05, t + 0.06); g.gain.exponentialRampToValueAtTime(0.0001, t + 0.2); src.connect(bp).connect(g).connect(ac.destination); src.start(t); src.stop(t + 0.2); tone(880, 0.25, 0.03, 0.08, "sine"); }
    } catch {}
  }
  function sprinkles(el) {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const r = el.getBoundingClientRect(), s = ui();
    const cols = [COLORS.plan, COLORS.coral, COLORS.fun];
    for (let i = 0; i < 24; i++) {
      const p = document.createElement("i");
      const w = 4 + Math.random() * 4, h = Math.random() < 0.5 ? w : w * 2.2;
      p.className = "sp";
      p.style.cssText = `left:${r.left + r.width / 2}px;top:${r.top + r.height / 2}px;width:${w}px;height:${h}px;background:${cols[i % 3]}`;
      s.appendChild(p);
      const a = -Math.PI / 2 + (Math.random() - 0.5) * Math.PI * 1.3, d = 50 + Math.random() * 90, dx = Math.cos(a) * d, dy = Math.sin(a) * d, rot = (Math.random() - 0.5) * 720;
      p.animate([{ transform: "translate(0,0)", opacity: 1 }, { transform: `translate(${dx}px,${dy}px) rotate(${rot / 2}deg)`, opacity: 1, offset: 0.45 }, { transform: `translate(${dx * 1.15}px,${dy + 70}px) rotate(${rot}deg)`, opacity: 0 }], { duration: 800 + Math.random() * 300, easing: "cubic-bezier(.2,.8,.3,1)" }).onfinish = () => p.remove();
    }
  }

  const KIND_COLOR = { drift: COLORS.coral, work_due: COLORS.coral, fun_done: COLORS.fun, pre_break: COLORS.plan, zone_out: COLORS.plan, go_deeper: COLORS.fun, reflect: COLORS.fun, recall: COLORS.fun, body_break: COLORS.fun, wind_down: COLORS.plan };
  let card = null, ticker = 0;
  const clock = (s) => (s >= 3600 ? Math.floor(s / 3600) + ":" + String(Math.floor(s / 60) % 60).padStart(2, "0") : Math.floor(s / 60)) + ":" + String(s % 60).padStart(2, "0");
  function closeCard() {
    clearInterval(ticker);
    if (!card) return;
    const c = card; card = null;
    c.classList.remove("show");
    setTimeout(() => c.remove(), 180);
  }
  // When each off-course stretch began, by nudge id, so a card shown again keeps counting instead of starting over.
  const starts = new Map();
  const since = (id, secs) => { if (!starts.has(id)) starts.set(id, Date.now() - secs * 1000); return starts.get(id); };
  function showCard({ id, kind, label, title, body, primary, secondary, input, off_secs }, onPrimary, onSecondary) {
    const s = ui();
    closeCard();
    const c = document.createElement("div");
    c.className = "card";
    c.innerHTML = `<span class="kind"></span><h3></h3><p></p>${input ? '<input placeholder="One line is enough">' : ""}<div class="row"><button class="sec"></button><button class="pri"><span class="lb"></span><span class="ic"><svg viewBox="0 0 24 24" fill="none" stroke="#1b1b1d" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M13 6l6 6-6 6"/></svg></span></button></div>`;
    c.querySelector(".kind").textContent = label;
    c.querySelector(".kind").style.background = KIND_COLOR[kind] || COLORS.plan;
    if (off_secs > 0) {
      // Off course: a red block with a clock that keeps running, the actions beside it.
      c.classList.add("hot");
      c.innerHTML = '<div class="blk"><i></i><div><b></b><span>Off course</span></div></div><div class="acts"><button class="pri"><span class="lb"></span><span class="ic"><svg viewBox="0 0 24 24" fill="none" stroke="#1b1b1d" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M13 6l6 6-6 6"/></svg></span></button><button class="sec"></button></div>';
      const b = c.querySelector(".blk b"), t0 = since(id, off_secs);
      const tick = () => { b.textContent = clock(Math.max(off_secs, Math.floor((Date.now() - t0) / 1000))); };
      tick();
      ticker = setInterval(tick, 1000);
    } else {
      c.querySelector("h3").textContent = title;
      c.querySelector("p").textContent = body;
      if (!body) c.querySelector("p").remove();
    }
    c.querySelector(".pri .lb").textContent = primary;
    const sec = c.querySelector(".sec");
    if (secondary) sec.textContent = secondary; else sec.remove();
    c.querySelector(".pri").onclick = (e) => onPrimary(e.currentTarget, c.querySelector("input")?.value || "");
    if (secondary) sec.onclick = () => { onSecondary(); closeCard(); };
    s.appendChild(c);
    card = c;
    requestAnimationFrame(() => requestAnimationFrame(() => c.classList.add("show")));
  }
  // The breath before switching: 5 seconds, in then out. `then` runs when it ends.
  function breath(text, then) {
    const s = ui();
    const b = document.createElement("div");
    b.className = "breath";
    b.innerHTML = "<i></i><span></span><small></small>";
    b.querySelector("span").textContent = "Breathe in";
    b.querySelector("small").textContent = text;
    s.appendChild(b);
    requestAnimationFrame(() => b.classList.add("show"));
    setTimeout(() => { b.querySelector("span").textContent = "Breathe out"; }, 2500);
    setTimeout(() => { b.classList.remove("show"); setTimeout(() => b.remove(), 250); then && then(); }, 5000);
  }
  let askEl = null;
  function ask(m) {
    const s = ui();
    askEl?.remove();
    const a = document.createElement("div");
    a.className = "ask";
    a.innerHTML = '<span></span><button class="yes">Yes</button><button class="no">No, switch<b class="ic"><svg viewBox="0 0 24 24" fill="none" stroke="#1b1b1d" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M13 6l6 6-6 6"/></svg></b></button>';
    a.querySelector("span").textContent = `Is this for ${m.taskTitle || "your task"}?`;
    const done = (yes) => { send({ type: "ask_answer", task: m.task, item: m.item, yes }); a.classList.remove("show"); setTimeout(() => a.remove(), 300); };
    a.querySelector(".yes").onclick = () => { sound("tap"); done(true); };
    a.querySelector(".no").onclick = (e) => { sprinkles(e.currentTarget); sound("chime"); done(false); };
    sound("swoosh");
    s.appendChild(a);
    askEl = a;
    requestAnimationFrame(() => requestAnimationFrame(() => a.classList.add("show")));
  }

  chrome.runtime.onMessage.addListener((m, _s, reply) => {
    if (m.type === "report") { report(); return; }
    if (m.type === "quiet") { applyQuiet(m.css); return; }
    if (m.type === "seek") {
      const v = document.querySelector("video");
      // ifFar: the tab was already open; only jump if it is far from the saved spot.
      if (v) { if (!m.ifFar || Math.abs(v.currentTime - m.to) > 20) v.currentTime = m.to; if (m.play) v.play().catch(() => {}); }
      return;
    }
    if (m.type === "rewind") {
      const v = document.querySelector("video");
      if (v) { v.currentTime = Math.max(0, v.currentTime - (m.secs || 120)); v.play().catch(() => {}); }
      return;
    }
    if (m.type === "pause") { document.querySelector("video")?.pause(); return; }
    if (m.type === "close") { closeCard(); return; }
    if (m.type === "breath") { breath(m.text); return; }
    if (m.type === "ask") { ask(m); reply(true); return; }
    if (m.type === "nudge") {
      const n = m.nudge;
      showCard({ ...n, input: n.kind === "reflect" },
        (btn, text) => {
          const switching = !!n.task && ["drift", "work_due", "fun_done", "break_over"].includes(n.kind);
          const answer = () => send({ type: "nudge_response", id: n.id, choice: "primary", text });
          if (switching) {
            sound("chime");
            closeCard();
            // Bobbin takes it from here: which material (if needed), then the full-screen breath (if on), then the switch.
            answer();
          } else { sprinkles(btn); sound("done"); answer(); setTimeout(closeCard, 380); }
        },
        () => { sound("soft"); send({ type: "nudge_response", id: n.id, choice: "secondary" }); });
      send({ type: "shown", id: n.id });
      reply(true);
      return;
    }
    if (m.type === "claim") {
      showCard({ kind: "pre_break", label: "Task finished", title: `${m.title} done`, body: m.detail, primary: "Claim", secondary: "Not yet" },
        (btn) => { sprinkles(btn); sound("done"); send({ type: "claim_response", task: m.task, claim: true }); setTimeout(closeCard, 420); },
        () => send({ type: "claim_response", task: m.task, claim: false }));
      reply(true);
      return;
    }
  });

  report();
})();
