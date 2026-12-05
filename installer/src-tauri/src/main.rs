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

#[tauri::command]
fn launch(app: tauri::AppHandle, guide: bool) {
    let exe = if app_exe().exists() { app_exe() } else { install_dir().join("bobbin.exe") };
    let _ = std::process::Command::new(exe).spawn();
    if guide {
        let _ = std::process::Command::new("explorer").arg("https://github.com/its-sleepy-saad/bobbin#install").spawn();
    }
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![info, install, launch])
        .run(tauri::generate_context!())
        .expect("Bobbin Setup failed to start");
}
