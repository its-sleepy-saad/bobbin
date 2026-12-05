// Bobbin's installer: our own screens on top, Tauri's tested setup doing the work underneath, silently.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::{json, Value};
use std::path::PathBuf;

static PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.bin"));

fn env_path(k: &str) -> PathBuf {
    PathBuf::from(std::env::var(k).unwrap_or_default())
}
/// Where the per-user setup puts Bobbin.
fn install_dir() -> PathBuf {
    env_path("LOCALAPPDATA").join("Bobbin")
}
fn app_exe() -> PathBuf {
    install_dir().join("Bobbin.exe")
}

#[tauri::command]
fn info() -> Value {
    json!({ "version": env!("CARGO_PKG_VERSION"), "dir": install_dir().to_string_lossy() })
}

#[cfg(windows)]
fn run_hidden(cmd: &mut std::process::Command) -> std::io::Result<std::process::ExitStatus> {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000).status()
}
#[cfg(not(windows))]
fn run_hidden(cmd: &mut std::process::Command) -> std::io::Result<std::process::ExitStatus> {
    cmd.status()
}

fn do_install(autostart: bool, desktop: bool) -> Result<(), String> {
    if PAYLOAD.len() < 1024 {
        return Err("This copy of the installer is empty. Download it again.".into());
    }
    let tmp = std::env::temp_dir().join("bobbin-setup");
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let setup = tmp.join("Bobbin_payload_setup.exe");
    std::fs::write(&setup, PAYLOAD).map_err(|e| format!("Couldn't unpack: {e}"))?;
    // /S: silent. The setup installs for this user only, so no administrator prompt.
    let st = run_hidden(std::process::Command::new(&setup).arg("/S")).map_err(|e| format!("Couldn't start setup: {e}"))?;
    let _ = std::fs::remove_file(&setup);
    if !st.success() {
        return Err(format!("Setup stopped with code {}", st.code().unwrap_or(-1)));
    }
    if !app_exe().exists() && !install_dir().join("bobbin.exe").exists() {
        return Err("Bobbin didn't end up in its folder.".into());
    }
    // The desktop shortcut follows the switch, whatever the setup did by default.
    let exe = app_exe();
    let script = if desktop {
        format!("$d=[Environment]::GetFolderPath('Desktop');$s=(New-Object -ComObject WScript.Shell).CreateShortcut(\"$d\\Bobbin.lnk\");$s.TargetPath='{}';$s.Save()", exe.display())
    } else {
        "$d=[Environment]::GetFolderPath('Desktop');Remove-Item \"$d\\Bobbin.lnk\" -ErrorAction SilentlyContinue".to_string()
    };
    let _ = run_hidden(std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]));
    // Bobbin reads this on first start: whether to start with Windows.
    let cfg = env_path("APPDATA").join("app.bobbin.desktop");
    let _ = std::fs::create_dir_all(&cfg);
    let _ = std::fs::write(cfg.join("installer.json"), json!({ "autostart": autostart }).to_string());
    Ok(())
}

/// Async so the window keeps animating while the setup runs.
#[tauri::command]
async fn install(autostart: bool, desktop: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || do_install(autostart, desktop)).await.map_err(|e| e.to_string())?
}

/// Browsers on this PC that can run Bobbin's extension.
fn find_browsers() -> Vec<(&'static str, &'static str, PathBuf)> {
    let pf = env_path("ProgramFiles");
    let pf86 = env_path("ProgramFiles(x86)");
    let local = env_path("LOCALAPPDATA");
    let list: [(&str, &str, [PathBuf; 3]); 3] = [
        ("chrome", "Chrome", [pf.join(r"Google\Chrome\Application\chrome.exe"), pf86.join(r"Google\Chrome\Application\chrome.exe"), local.join(r"Google\Chrome\Application\chrome.exe")]),
        ("edge", "Edge", [pf86.join(r"Microsoft\Edge\Application\msedge.exe"), pf.join(r"Microsoft\Edge\Application\msedge.exe"), local.join(r"Microsoft\Edge\Application\msedge.exe")]),
        ("brave", "Brave", [pf.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"), pf86.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"), local.join(r"BraveSoftware\Brave-Browser\Application\brave.exe")]),
    ];
    list.into_iter().filter_map(|(id, name, paths)| paths.into_iter().find(|p| p.exists()).map(|p| (id, name, p))).collect()
}

#[tauri::command]
fn browsers() -> Value {
    json!(find_browsers().into_iter().map(|(id, name, _)| json!({ "id": id, "name": name })).collect::<Vec<_>>())
}

/// Where the extension lives after install (it ships inside Bobbin's folder and updates with it).
#[tauri::command]
fn ext_dir() -> String {
    install_dir().join("extension").to_string_lossy().to_string()
}

/// Open a browser straight on its extensions page.
#[tauri::command]
fn open_extensions(id: String) -> Result<(), String> {
    let (_, _, exe) = find_browsers().into_iter().find(|(b, _, _)| *b == id).ok_or("not found")?;
    let page = if id == "edge" { "edge://extensions" } else { "chrome://extensions" };
    std::process::Command::new(exe).arg(page).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn show_folder() {
    let _ = std::process::Command::new("explorer").arg(install_dir().join("extension")).spawn();
}

/// Start Bobbin (it registers itself with the browsers so the extension connects without a code).
#[tauri::command]
fn launch() {
    let exe = if app_exe().exists() { app_exe() } else { install_dir().join("bobbin.exe") };
    let _ = std::process::Command::new(exe).spawn();
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![info, install, launch, quit, browsers, ext_dir, open_extensions, show_folder])
        .run(tauri::generate_context!())
        .expect("Bobbin Setup failed to start");
}
