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

type Svc<'a> = State<'a, Arc<Service>>;
type Pending = Arc<Mutex<Option<Value>>>;

struct TauriUi {
    app: AppHandle,
    pending: Pending,
}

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
        let _ = w.set_size(tauri::LogicalSize::new(440.0, height.clamp(120.0, 420.0)));
        place_card(&w);
    }
}

#[tauri::command]
fn show_main_window(app: AppHandle) {
    show_main(&app);
}

fn main() {
    let minimized = std::env::args().any(|a| a == "--minimized");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .setup(move |app| {
            let handle = app.handle().clone();
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let pending: Pending = Arc::new(Mutex::new(None));
            let ui = Arc::new(TauriUi { app: handle.clone(), pending: pending.clone() });
            let svc = Service::new(&dir.join("bobbin.db"), ui);
            app.manage(pending);
            app.manage(svc.clone());

            // Start with Windows, once.
            let _ = app.autolaunch().enable();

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
            card_ready, fit_card, show_main_window
        ])
        .run(tauri::generate_context!())
        .expect("Bobbin failed to start");
}
