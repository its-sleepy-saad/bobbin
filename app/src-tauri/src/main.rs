// Bobbin's desktop shell: two windows, a tray icon, and thin commands into the host service.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};

use bobbin_core::{Choice, Kind, Resource};
use bobbin_host::{win, ws, Service, Ui};
use serde_json::{json, Value};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_updater::UpdaterExt;

type Svc<'a> = State<'a, Arc<Service>>;
type Pending = Arc<Mutex<Option<Value>>>;

struct TauriUi {
    app: AppHandle,
    pending: Pending,
    breath: BreathMsg,
}

/// The breath to show, kept until the breath window says it has loaded.
#[derive(Clone, Default)]
struct BreathMsg(Arc<Mutex<Option<Value>>>);

impl Ui for TauriUi {
    fn emit(&self, event: &str, payload: Value) {
        let _ = self.app.emit(event, payload);
    }
    fn show_card(&self, payload: Value) {
        *self.pending.lock().unwrap() = Some(payload.clone());
        if let Some(w) = self.app.get_webview_window("card") {
            place_card(&w);
            let _ = w.show();
            let _ = self.app.emit_to("card", "card", payload);
        }
    }
    fn hide_card(&self) {
        *self.pending.lock().unwrap() = None;
        if let Some(w) = self.app.get_webview_window("card") {
            let _ = w.hide();
        }
    }
    fn show_main(&self) {
        show_main(&self.app);
    }
    fn show_breath(&self, title: &str) -> bool {
        let Some(w) = self.app.get_webview_window("breath") else { return false };
        let msg = json!({ "title": title });
        *self.breath.0.lock().unwrap() = Some(msg.clone());
        // Cover the whole screen the person is looking at (the one with the mouse on it).
        let mon = self.app.cursor_position().ok().and_then(|p| self.app.monitor_from_point(p.x, p.y).ok().flatten()).or_else(|| self.app.primary_monitor().ok().flatten());
        if let Some(m) = mon {
            let _ = w.set_position(*m.position());
            let _ = w.set_size(*m.size());
        }
        let _ = w.set_always_on_top(true);
        let _ = w.show();
        let _ = w.set_focus();
        let _ = self.app.emit_to("breath", "breath", msg);
        // If the page never answers, don't leave the screen covered: switch and close after 9 s.
        let app = self.app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(9));
            if app.get_webview_window("breath").and_then(|w| w.is_visible().ok()).unwrap_or(false) {
                end_breath(&app);
            }
        });
        true
    }
}

/// Switch while the breath still covers the screen, then fade it away onto the material.
fn end_breath(app: &AppHandle) {
    app.state::<Arc<Service>>().finish_switch();
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(650));
        if let Some(w) = app.get_webview_window("breath") {
            let _ = w.hide();
        }
    });
}

#[tauri::command]
fn breath_ready(app: AppHandle, b: State<BreathMsg>) {
    if let Some(m) = b.0.lock().unwrap().clone() {
        if app.get_webview_window("breath").and_then(|w| w.is_visible().ok()).unwrap_or(false) {
            let _ = app.emit_to("breath", "breath", m);
        }
    }
}

#[tauri::command]
fn breath_done(app: AppHandle, b: State<BreathMsg>) {
    *b.0.lock().unwrap() = None;
    end_breath(&app);
}

/// The mouse is over the card: take focus so the first click counts.
#[tauri::command]
fn card_focus(app: AppHandle) {
    if let Some(w) = app.get_webview_window("card") {
        let _ = w.set_focus();
    }
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Bottom-right corner of the screen, above the taskbar.
fn place_card(w: &tauri::WebviewWindow) {
    let mon = match w.current_monitor() {
        Ok(Some(m)) => Some(m),
        _ => w.primary_monitor().ok().flatten(),
    };
    if let Some(m) = mon {
        let (mp, ms, sf) = (m.position(), m.size(), m.scale_factor());
        // A hidden window can report no size yet, so fall back to the size it's built with.
        let size = w.outer_size().unwrap_or_default();
        let cw = (size.width as i32).max((440.0 * sf) as i32);
        let ch = (size.height as i32).max((120.0 * sf) as i32);
        let margin = (16.0 * sf) as i32;
        let x = mp.x + ms.width as i32 - cw - margin;
        let y = mp.y + ms.height as i32 - ch - margin * 4;
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
}

// ---------- Commands ----------

#[tauri::command]
fn state(svc: Svc) -> Value {
    svc.snapshot()
}

#[tauri::command]
fn onboard(svc: Svc, areas: Vec<String>, subs: Vec<String>, apps: Vec<String>, sleep: u32, wake: u32, skip_quiet: bool) -> Value {
    svc.onboard(areas, subs, apps, sleep, wake, skip_quiet);
    svc.snapshot()
}

#[tauri::command]
fn add_task(svc: Svc, title: String, kind: String, mins: u32, area: String) -> Value {
    let kind: Kind = serde_json::from_value(json!(kind)).unwrap_or(Kind::Deep);
    svc.add_task(&title, kind, mins, &area)
}

#[tauri::command]
fn remove_task(svc: Svc, id: String) -> Value {
    svc.remove_task(&id);
    svc.snapshot()
}

#[tauri::command]
fn set_done(svc: Svc, id: String, done: bool) -> u32 {
    svc.set_done(&id, done)
}

#[tauri::command]
fn claim(svc: Svc, task: String) -> u32 {
    let xp = svc.set_done(&task, true);
    svc.to_ext(json!({ "type": "close" }));
    xp
}

#[tauri::command]
fn set_main(svc: Svc, id: String) -> Value {
    svc.set_main(&id);
    svc.snapshot()
}

#[tauri::command]
fn set_mins(svc: Svc, id: String, mins: u32) -> Value {
    svc.set_mins(&id, mins);
    svc.snapshot()
}

#[tauri::command]
fn start_task(svc: Svc, id: String) -> Value {
    svc.start_task(&id);
    svc.snapshot()
}

#[tauri::command]
fn attach(svc: Svc, id: String, resource: Value) -> Result<Value, String> {
    let r: Resource = serde_json::from_value(resource).map_err(|e| e.to_string())?;
    svc.attach(&id, r);
    Ok(svc.snapshot())
}

#[tauri::command]
fn set_energy(svc: Svc, energy: String) {
    svc.set_energy(&energy);
}

#[tauri::command]
fn free_day(svc: Svc) -> Value {
    svc.free_day();
    svc.snapshot()
}

#[tauri::command]
fn same_as_yesterday(svc: Svc) -> Value {
    svc.same_as_yesterday();
    svc.snapshot()
}

#[tauri::command]
fn new_day(svc: Svc) -> Value {
    svc.new_day();
    svc.snapshot()
}

#[tauri::command]
fn sort(svc: Svc, item: String, useful: bool) {
    svc.sort(&item, useful);
}

#[tauri::command]
fn pause(svc: Svc, minutes: i64) {
    svc.pause(minutes);
}

#[tauri::command]
fn end_quiet(svc: Svc) -> Value {
    svc.end_quiet_days();
    svc.snapshot()
}

#[tauri::command]
fn search(svc: Svc, q: String) -> Value {
    svc.search(&q)
}

#[tauri::command]
fn open_url(url: String) {
    if url.starts_with("https://") || url.starts_with("http://") {
        win::shell_open(&url, &[]);
    }
}

#[tauri::command]
fn app_list(svc: Svc, q: String) -> Value {
    svc.app_list(&q)
}

#[tauri::command]
async fn browse_app(svc: State<'_, Arc<Service>>) -> Result<Value, String> {
    let s = svc.inner().clone();
    let r = tauri::async_runtime::spawn_blocking(move || s.browse_app()).await.map_err(|e| e.to_string())?;
    Ok(serde_json::to_value(r).unwrap_or(Value::Null))
}

#[tauri::command]
fn pick_material(svc: Svc, task: String, i: usize) {
    svc.pick_material(&task, i);
}

#[tauri::command]
fn remove_material(svc: Svc, task: String, i: usize) -> Value {
    svc.remove_material(&task, i);
    svc.snapshot()
}

#[tauri::command]
fn respond(svc: Svc, id: String, primary: bool, text: Option<String>) -> Value {
    svc.respond(&id, if primary { Choice::Primary } else { Choice::Secondary }, text)
}

#[tauri::command]
fn hide_card(app: AppHandle, pending: State<Pending>) {
    *pending.lock().unwrap() = None;
    if let Some(w) = app.get_webview_window("card") {
        let _ = w.hide();
    }
}

/// The card window finished loading: hand it anything that arrived before it was ready.
#[tauri::command]
fn card_ready(app: AppHandle, pending: State<Pending>) {
    if let Some(p) = pending.lock().unwrap().clone() {
        let _ = app.emit_to("card", "card", p);
    }
}

/// The card measured itself: shrink the window to fit and put it back in the corner.
#[tauri::command]
fn fit_card(app: AppHandle, height: f64) {
    if let Some(w) = app.get_webview_window("card") {
        let _ = w.set_size(tauri::LogicalSize::new(440.0, height.clamp(120.0, 560.0)));
        place_card(&w);
    }
}

#[tauri::command]
fn configure(svc: Svc, values: Value) -> Value {
    svc.configure(&values);
    svc.snapshot()
}

#[tauri::command]
fn end_day(svc: Svc) -> Value {
    svc.end_day();
    svc.snapshot()
}

/// WebView2 is shared by all windows, so every window must start it with the same options.
/// These turn off its background network chatter (updates, SmartScreen, telemetry).
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-background-networking --disable-component-update --disable-domain-reliability";

/// Clicking a result in the picker sends the page here instead of opening it.
const PICK_SCRIPT: &str = r##"
(() => {
  if (window.__bobbinPick) return; window.__bobbinPick = 1;
  const send = (u, t) => { location.href = "https://bobbin.pick/?u=" + encodeURIComponent(u) + "&t=" + encodeURIComponent((t || "").trim()); };
  const close = () => { location.href = "https://bobbin.pick/?close=1"; };
  document.addEventListener("keydown", (e) => { if (e.key === "Escape") close(); }, true);
  const deco = () => {
    if (!document.body || document.getElementById("bobbin-x")) return;
    const st = document.createElement("style");
    st.textContent = "#bobbin-x{position:fixed;top:10px;right:10px;z-index:2147483647;width:30px;height:30px;border-radius:50%;border:0;background:#f2806e;color:#1b1b1d;font:600 16px/30px system-ui;cursor:pointer;box-shadow:0 2px 8px rgba(0,0,0,.25);transition:transform .15s}#bobbin-x:active{transform:scale(.88)}" +
      "ytd-mini-guide-renderer,#guide,tp-yt-app-drawer,#voice-search-button,ytd-masthead #end{display:none!important}ytd-page-manager{margin-left:0!important}" +
      "::-webkit-scrollbar{width:12px;height:12px;background:transparent}::-webkit-scrollbar-track{background:transparent}::-webkit-scrollbar-thumb{background-color:rgba(128,128,140,.45);border-radius:999px;border:3px solid transparent;background-clip:padding-box}::-webkit-scrollbar-thumb:active{background-color:#8b8ef6}";
    document.head.appendChild(st);
    const b = document.createElement("button"); b.id = "bobbin-x"; b.textContent = "\u00d7"; b.title = "Close"; b.onclick = close;
    document.body.appendChild(b);
  };
  document.addEventListener("DOMContentLoaded", deco); setTimeout(deco, 800);
  document.addEventListener("click", (e) => {
    const a = e.target.closest && e.target.closest("a[href]");
    if (!a) return;
    let h; try { h = new URL(a.href, location.href); } catch { return; }
    if (location.hostname.endsWith("youtube.com")) {
      const v = h.searchParams.get("v"), sh = h.pathname.startsWith("/shorts/") ? h.pathname.split("/")[2] : null;
      if (h.pathname === "/watch" && v || sh) {
        e.preventDefault(); e.stopImmediatePropagation();
        const box = a.closest("ytd-video-renderer,ytd-rich-item-renderer,ytd-compact-video-renderer,ytd-playlist-video-renderer,ytd-reel-item-renderer,yt-lockup-view-model");
        const t = (box && box.querySelector("#video-title,h3") || a).textContent;
        send("https://www.youtube.com/watch?v=" + (v || sh), t);
      }
    } else if (/(^|\.)google\./.test(location.hostname)) {
      let target = h;
      if (h.pathname === "/url" && h.searchParams.get("q")) target = new URL(h.searchParams.get("q"));
      if (/(^|\.)google\./.test(target.hostname)) return;
      e.preventDefault(); e.stopImmediatePropagation();
      const t = (a.querySelector("h3") || a).textContent;
      send(target.href, t);
    }
  }, true);
})();
"##;

/// A small window with the real YouTube or Google results. A click attaches the result to the task.
/// A popover beside the material card with the real YouTube or Google results. A click attaches the result.
/// Async on purpose: building a window inside a synchronous command deadlocks WebView2 on Windows.
#[tauri::command]
async fn open_picker(app: AppHandle, url: String, task: String, x: f64, y: f64) -> Result<(), String> {
    let parsed: tauri::Url = url.parse().map_err(|_| "bad url".to_string())?;
    if !matches!(parsed.host_str(), Some(h) if h.ends_with("youtube.com") || h.contains("google.")) {
        return Err("only YouTube and Google".into());
    }
    if let Some(w) = app.get_webview_window("picker") {
        let _ = w.destroy();
    }
    let main = app.get_webview_window("main").ok_or("no main window")?;
    let sf = main.scale_factor().map_err(|e| e.to_string())?;
    let ip = main.inner_position().map_err(|e| e.to_string())?;
    let is = main.inner_size().map_err(|e| e.to_string())?;
    let (w, h) = (500.0, 640.0_f64.min(is.height as f64 / sf - 40.0).max(360.0));
    // Left of the material card, centred on the Pick button, kept inside Bobbin's window.
    let (ox, oy) = (ip.x as f64 / sf, ip.y as f64 / sf);
    let px = (ox + x - w - 14.0).max(ox + 10.0);
    let py = (oy + y - h / 2.0).clamp(oy + 10.0, oy + is.height as f64 / sf - h - 10.0);
    let handle = app.clone();
    let win = tauri::WebviewWindowBuilder::new(&app, "picker", tauri::WebviewUrl::External(parsed))
        .title("Bobbin")
        .inner_size(w, h)
        .position(px, py)
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .shadow(true)
        .focused(true)
        .parent(&main)
        .map_err(|e| e.to_string())?
        .additional_browser_args(BROWSER_ARGS)
        .initialization_script(PICK_SCRIPT)
        .on_navigation(move |u| {
            if u.host_str() != Some("bobbin.pick") {
                return true;
            }
            let q: std::collections::HashMap<String, String> = u.query_pairs().into_owned().collect();
            let link = q.get("u").cloned().unwrap_or_default();
            let h = handle.clone();
            let task = task.clone();
            // Leave the navigation callback before touching windows.
            std::thread::spawn(move || {
                if link.starts_with("https://") || link.starts_with("http://") {
                    let title = q.get("t").cloned().filter(|t| !t.is_empty()).unwrap_or_else(|| link.clone());
                    if let Some(svc) = h.try_state::<Arc<Service>>() {
                        svc.pick(&task, &link, &title);
                    }
                    let _ = h.emit_to("main", "picked", json!({ "task": task, "title": title }));
                }
                if let Some(w) = h.get_webview_window("picker") {
                    let _ = w.close();
                }
            });
            false
        })
        .build()
        .map_err(|e| e.to_string())?;
    // Like a popover: clicking anywhere else closes it.
    let opened = std::time::Instant::now();
    let h2 = app.clone();
    win.on_window_event(move |e| {
        if let WindowEvent::Focused(false) = e {
            if opened.elapsed().as_millis() > 700 {
                let h = h2.clone();
                std::thread::spawn(move || {
                    if let Some(w) = h.get_webview_window("picker") {
                        let _ = w.close();
                    }
                });
            }
        }
    });
    Ok(())
}

/// Look for a newer Bobbin on GitHub Releases. Tells the screens if there is one.
#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Value, String> {
    let up = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let v = match up {
        Some(u) => json!({ "version": u.version, "current": u.current_version, "notes": u.body }),
        None => json!({ "current": app.package_info().version.to_string() }),
    };
    if v.get("version").is_some() {
        let _ = app.emit("update", v.clone());
    }
    Ok(v)
}

/// Download, check the signature, install quietly, restart.
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    let up = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let Some(u) = up else { return Ok(()) };
    let h = app.clone();
    let mut got = 0usize;
    u.download_and_install(
        move |chunk, total| {
            got += chunk;
            if let Some(t) = total {
                let _ = h.emit("update_progress", (got as f64 / t as f64 * 100.0).round());
            }
        },
        || {},
    )
    .await
    .map_err(|e| e.to_string())?;
    app.restart();
}

#[tauri::command]
fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
fn show_main_window(app: AppHandle) {
    show_main(&app);
}

fn main() {
    // Started by a browser as the native messaging host: hand over the pairing code and quit, no window.
    if std::env::args().any(|a| a.starts_with("chrome-extension://")) {
        let base = if cfg!(windows) {
            std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default())
        } else {
            std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share")
        };
        bobbin_host::native::serve(&base.join("app.bobbin.desktop").join("bobbin.db"));
        return;
    }
    let minimized = std::env::args().any(|a| a == "--minimized");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let handle = app.handle().clone();
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let pending: Pending = Arc::new(Mutex::new(None));
            let breath = BreathMsg::default();
            app.manage(breath.clone());
            let ui = Arc::new(TauriUi { app: handle.clone(), pending: pending.clone(), breath });
            let svc = Service::new(&dir.join("bobbin.db"), ui);
            app.manage(pending);
            // Let the browser extension find Bobbin and connect on its own.
            if let Ok(exe) = std::env::current_exe() {
                let _ = bobbin_host::native::register(&exe, &dir);
            }
            app.manage(svc.clone());

            // Start with Windows unless the installer's switch said no. The installer leaves its choice in a file.
            let choice = dir.join("installer.json");
            if let Ok(t) = std::fs::read_to_string(&choice) {
                if let Ok(v) = serde_json::from_str::<Value>(&t) {
                    svc.db.lock().unwrap().set("autostart", if v["autostart"].as_bool() == Some(false) { "false" } else { "true" });
                }
                let _ = std::fs::remove_file(&choice);
            }
            if svc.db.lock().unwrap().get("autostart").as_deref() == Some("false") {
                let _ = app.autolaunch().disable();
            } else {
                let _ = app.autolaunch().enable();
            }

            // Tray
            let open = MenuItem::with_id(app, "open", "Open Bobbin", true, None::<&str>)?;
            let pause = MenuItem::with_id(app, "pause", "Pause for an hour", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &pause, &quit])?;
            let tray_svc = svc.clone();
            let mut tray = TrayIconBuilder::with_id("bobbin")
                .tooltip("Bobbin")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, ev| match ev.id().as_ref() {
                    "open" => show_main(app),
                    "pause" => tray_svc.pause(60),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        show_main(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            // Look for updates a minute after start, then every 6 hours.
            let uh = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio_sleep(60).await;
                loop {
                    let _ = check_update(uh.clone()).await;
                    tokio_sleep(6 * 3600).await;
                }
            });

            // Browser bridge, window watcher and the minute tick.
            ws::start(svc.clone());

            if !minimized {
                show_main(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Closing hides Bobbin; it keeps watching from the tray.
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            state, onboard, add_task, remove_task, set_done, claim, set_main, set_mins, start_task, attach, set_energy,
            free_day, same_as_yesterday, new_day, sort, pause, end_quiet, search, open_url, respond, hide_card,
            card_ready, fit_card, show_main_window, configure, end_day, open_picker, check_update, install_update, app_version, pick_material, remove_material, app_list, browse_app, breath_ready, breath_done, card_focus
        ])
        .run(tauri::generate_context!())
        .expect("Bobbin failed to start");
}

async fn tokio_sleep(secs: u64) {
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(secs));
        let _ = tx.send(());
    });
    let _ = tauri::async_runtime::spawn_blocking(move || rx.recv()).await;
}
