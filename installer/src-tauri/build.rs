// The real installer (Tauri's setup for the app) rides inside this exe.
// CI points BOBBIN_PAYLOAD at it; local builds get an empty stand-in.
fn main() {
    println!("cargo:rerun-if-env-changed=BOBBIN_PAYLOAD");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("payload.bin");
    match std::env::var("BOBBIN_PAYLOAD") {
        Ok(p) if !p.is_empty() => {
            println!("cargo:rerun-if-changed={p}");
            std::fs::copy(&p, &out).expect("BOBBIN_PAYLOAD not found");
        }
        _ => std::fs::write(&out, b"").unwrap(),
    }
    tauri_build::build()
}
