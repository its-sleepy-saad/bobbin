//! Native messaging: the browser extension asks the app for its pairing code directly, so nobody types it.
//! The browser starts `Bobbin.exe chrome-extension://<id>/`, sends one message and reads one reply.
//! Only the extension ID listed in the host manifest may start it.
use crate::db::Db;
use std::io::{Read, Write};
use std::path::Path;

/// Bobbin's extension ID, fixed by the key in its manifest.
pub const EXTENSION_ID: &str = "ompnpjennnecnggjpgcmpilgmikgnplc";
pub const HOST_NAME: &str = "app.bobbin.host";

/// Answer one request on stdin/stdout, then return.
pub fn serve(db_path: &Path) {
    let mut len = [0u8; 4];
    let mut stdin = std::io::stdin();
    if stdin.read_exact(&mut len).is_err() {
        return;
    }
    let n = u32::from_le_bytes(len) as usize;
    let mut buf = vec![0u8; n.min(64 * 1024)];
    let _ = stdin.read_exact(&mut buf);
    let token = match Db::open(db_path) {
        Ok(db) => db.get("token").unwrap_or_else(|| {
            let t = crate::service::rand_token();
            db.set("token", &t);
            t
        }),
        Err(_) => String::new(),
    };
    let reply = serde_json::json!({ "token": token }).to_string();
    let mut out = std::io::stdout();
    let _ = out.write_all(&(reply.len() as u32).to_le_bytes());
    let _ = out.write_all(reply.as_bytes());
    let _ = out.flush();
}

/// Tell Chrome, Edge and Brave where the host is. Per-user registry keys: no admin rights needed.
pub fn register(exe: &Path, data_dir: &Path) -> std::io::Result<()> {
    let manifest = data_dir.join("native-host.json");
    let body = serde_json::json!({
        "name": HOST_NAME,
        "description": "Bobbin",
        "path": exe.to_string_lossy(),
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{EXTENSION_ID}/")],
    });
    std::fs::create_dir_all(data_dir)?;
    std::fs::write(&manifest, body.to_string())?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        for root in ["Software\\Google\\Chrome", "Software\\Microsoft\\Edge", "Software\\BraveSoftware\\Brave-Browser", "Software\\Chromium"] {
            let key = format!("HKCU\\{root}\\NativeMessagingHosts\\{HOST_NAME}");
            let _ = std::process::Command::new("reg")
                .args(["add", &key, "/ve", "/t", "REG_SZ", "/d", &manifest.to_string_lossy(), "/f"])
                .creation_flags(0x0800_0000)
                .status();
        }
    }
    Ok(())
}
