//! Windows collectors: which window is in front, idle time, scroll counts, and opening things.
//! Everything here is behind `cfg(windows)`; other platforms get harmless stand-ins so the rest builds and tests anywhere.

#[derive(Clone, Debug, Default)]
pub struct Foreground {
    pub exe: String,
    pub title: String,
}

pub const BROWSERS: &[&str] = &["chrome.exe", "msedge.exe", "brave.exe", "firefox.exe", "opera.exe", "vivaldi.exe", "arc.exe"];

pub fn is_browser(exe: &str) -> bool {
    BROWSERS.iter().any(|b| exe.eq_ignore_ascii_case(b))
}

#[cfg(windows)]
mod imp {
    use super::Foreground;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Mutex;
    use windows_sys::Win32::Foundation::{CloseHandle, HWND};
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, BringWindowToTop, EnumWindows, GetWindow, IsIconic, IsWindow, IsWindowVisible, SetForegroundWindow, ShowWindow,
        PostMessageW, WM_CLOSE, ASFW_ANY, GW_OWNER, SW_MINIMIZE, SW_RESTORE, CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowTextW, GetWindowThreadProcessId, SetWindowsHookExW,
        TranslateMessage, EVENT_SYSTEM_FOREGROUND, MSG, WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT, WM_MOUSEWHEEL,
    };

    pub static SCROLLS: AtomicU32 = AtomicU32::new(0);
    static CALLBACK: Mutex<Option<Box<dyn Fn(Foreground) + Send>>> = Mutex::new(None);

    pub fn foreground() -> Foreground {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return Foreground::default();
            }
            window_info(hwnd)
        }
    }

    /// The window in front right now, as a plain number so it can be stored.
    pub fn foreground_hwnd() -> isize {
        unsafe { GetForegroundWindow() as isize }
    }

    pub fn exe_of(hwnd: isize) -> String {
        unsafe {
            if hwnd == 0 || IsWindow(hwnd as HWND) == 0 {
                return String::new();
            }
            window_info(hwnd as HWND).exe
        }
    }

    /// Minimise a window (never close it: unsaved work stays safe).
    pub fn minimize(hwnd: isize) {
        unsafe {
            if hwnd != 0 && IsWindow(hwnd as HWND) != 0 {
                ShowWindow(hwnd as HWND, SW_MINIMIZE);
            }
        }
    }

    /// Ask a window to close, the same way its X button does: unsaved work still gets a "Save?" prompt.
    pub fn close_window(hwnd: isize) {
        unsafe {
            if hwnd != 0 && IsWindow(hwnd as HWND) != 0 {
                PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0);
            }
        }
    }

    /// Let any process (the browser) take the foreground for a moment. Called right after the user clicks Bobbin.
    pub fn allow_foreground() {
        unsafe {
            AllowSetForegroundWindow(ASFW_ANY);
        }
    }

    unsafe extern "system" fn find_browser(hwnd: HWND, lp: isize) -> i32 {
        // Windows come top to bottom, so the first visible browser window is the one used last.
        if IsWindowVisible(hwnd) == 0 || !GetWindow(hwnd, GW_OWNER).is_null() {
            return 1;
        }
        let info = window_info(hwnd);
        if super::is_browser(&info.exe) && !info.title.is_empty() {
            *(lp as *mut isize) = hwnd as isize;
            return 0;
        }
        1
    }

    /// Bring the most recently used browser window to the front.
    pub fn focus_browser() -> bool {
        unsafe {
            let mut found: isize = 0;
            EnumWindows(Some(find_browser), &mut found as *mut isize as isize);
            if found == 0 {
                return false;
            }
            let h = found as HWND;
            if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            // Windows only lets the program you're using change the front window, so borrow its input queue for a moment.
            let fg = GetForegroundWindow();
            let me = GetCurrentThreadId();
            let other = if fg.is_null() { 0 } else { GetWindowThreadProcessId(fg, std::ptr::null_mut()) };
            let joined = other != 0 && other != me && AttachThreadInput(me, other, 1) != 0;
            BringWindowToTop(h);
            let ok = SetForegroundWindow(h) != 0;
            if joined {
                AttachThreadInput(me, other, 0);
            }
            ok
        }
    }

    unsafe fn window_info(hwnd: HWND) -> Foreground {
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let mut exe = String::new();
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !h.is_null() {
            let mut path = [0u16; 1024];
            let mut len = path.len() as u32;
            if QueryFullProcessImageNameW(h, 0, path.as_mut_ptr(), &mut len) != 0 {
                let full = String::from_utf16_lossy(&path[..len as usize]);
                exe = full.rsplit('\\').next().unwrap_or("").to_string();
            }
            CloseHandle(h);
        }
        Foreground { exe, title }
    }

    unsafe extern "system" fn on_foreground(_h: HWINEVENTHOOK, _ev: u32, hwnd: HWND, _o: i32, _c: i32, _t: u32, _ms: u32) {
        let fg = window_info(hwnd);
        if let Ok(cb) = CALLBACK.lock() {
            if let Some(f) = cb.as_ref() {
                f(fg);
            }
        }
    }

    unsafe extern "system" fn on_mouse(code: i32, wparam: usize, lparam: isize) -> isize {
        if code >= 0 && wparam as u32 == WM_MOUSEWHEEL {
            SCROLLS.fetch_add(1, Ordering::Relaxed);
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    /// Starts a background thread with the window-switch hook and the scroll counter.
    pub fn start(cb: Box<dyn Fn(Foreground) + Send>) {
        *CALLBACK.lock().unwrap() = Some(cb);
        std::thread::spawn(|| unsafe {
            SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, std::ptr::null_mut(), Some(on_foreground), 0, 0, WINEVENT_OUTOFCONTEXT);
            SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), std::ptr::null_mut(), 0);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }

    /// Seconds since the last keyboard or mouse input anywhere on the PC.
    pub fn idle_seconds() -> u32 {
        unsafe {
            let mut lii = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
            if GetLastInputInfo(&mut lii) == 0 {
                return 0;
            }
            GetTickCount().wrapping_sub(lii.dwTime) / 1000
        }
    }

    pub fn take_scrolls() -> u32 {
        SCROLLS.swap(0, Ordering::Relaxed)
    }

    pub fn clipboard_text() -> Option<String> {
        arboard::Clipboard::new().ok()?.get_text().ok()
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Foreground;
    pub fn foreground() -> Foreground {
        Foreground::default()
    }
    pub fn foreground_hwnd() -> isize {
        0
    }
    pub fn exe_of(_h: isize) -> String {
        String::new()
    }
    pub fn minimize(_h: isize) {}
    pub fn close_window(_h: isize) {}
    pub fn allow_foreground() {}
    pub fn focus_browser() -> bool {
        false
    }
    pub fn start(_cb: Box<dyn Fn(Foreground) + Send>) {}
    pub fn idle_seconds() -> u32 {
        0
    }
    pub fn take_scrolls() -> u32 {
        0
    }
    pub fn clipboard_text() -> Option<String> {
        None
    }
}

pub use imp::*;

/// Open a file, folder, URL or app the way double-clicking would.
pub fn shell_open(target: &str, args: &[String]) {
    #[cfg(windows)]
    {
        // ShellExecuteW, not `cmd /C start`: cmd would cut a link at its first `&` (YouTube's `&t=860s`).
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let quoted = args.iter().map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() }).collect::<Vec<_>>().join(" ");
        let (op, file, params) = (wide("open"), wide(target), wide(&quoted));
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                if args.is_empty() { std::ptr::null() } else { params.as_ptr() },
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(target).args(args).spawn();
    }
}

/// SumatraPDF can open a PDF at a page; fall back to the default viewer.
pub fn open_pdf(path: &str, page: u32) {
    #[cfg(windows)]
    {
        let candidates = [
            std::env::var("LOCALAPPDATA").map(|p| format!("{p}\\SumatraPDF\\SumatraPDF.exe")).unwrap_or_default(),
            "C:\\Program Files\\SumatraPDF\\SumatraPDF.exe".to_string(),
        ];
        if let Some(exe) = candidates.iter().find(|p| !p.is_empty() && std::path::Path::new(p).exists()) {
            let _ = std::process::Command::new(exe).arg("-page").arg(page.to_string()).arg(path).spawn();
            return;
        }
    }
    let _ = page;
    shell_open(path, &[]);
}

/// Start Menu shortcuts, for the search bar's "App" rows.
pub fn start_menu_apps() -> Vec<(String, String)> {
    let mut out = vec![];
    let mut dirs = vec![];
    if let Ok(p) = std::env::var("ProgramData") {
        dirs.push(std::path::PathBuf::from(p).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Ok(p) = std::env::var("APPDATA") {
        dirs.push(std::path::PathBuf::from(p).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    fn walk(d: &std::path::Path, out: &mut Vec<(String, String)>, depth: u32) {
        if depth > 3 {
            return;
        }
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out, depth + 1);
                } else if p.extension().map_or(false, |x| x.eq_ignore_ascii_case("lnk")) {
                    let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
                    let low = name.to_lowercase();
                    if !low.contains("uninstall") && !low.contains("readme") && !low.contains("help") {
                        out.push((name, p.to_string_lossy().to_string()));
                    }
                }
            }
        }
    }
    for d in dirs {
        walk(&d, &mut out, 0);
    }
    out.sort();
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

/// The app Windows opens PDFs with: (its name, its exe).
pub fn default_pdf_reader() -> Option<(String, String)> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_NONE, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME};
        let ext: Vec<u16> = ".pdf".encode_utf16().chain(std::iter::once(0)).collect();
        let query = |what| unsafe {
            let mut buf = [0u16; 1024];
            let mut n = buf.len() as u32;
            if AssocQueryStringW(ASSOCF_NONE, what, ext.as_ptr(), std::ptr::null(), buf.as_mut_ptr(), &mut n) != 0 {
                return None;
            }
            let s = String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)]);
            Some(s.trim_end_matches('\0').to_string())
        };
        let exe = query(ASSOCSTR_EXECUTABLE).filter(|e| !e.is_empty())?;
        let name = query(ASSOCSTR_FRIENDLYAPPNAME).filter(|n| !n.is_empty()).unwrap_or_else(|| "PDF reader".into());
        return Some((name, exe));
    }
    #[allow(unreachable_code)]
    None
}

/// Windows' own "Open" box, for picking any app. Blocks until the person picks or cancels.
pub fn browse_app() -> Option<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let script = "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.Form -Property @{TopMost=$true}; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = 'Add an app to Bobbin'; $d.Filter = 'Apps and shortcuts|*.exe;*.lnk;*.bat;*.cmd|All files|*.*'; $d.InitialDirectory = [Environment]::GetFolderPath('ProgramFiles'); if ($d.ShowDialog($f) -eq 'OK') { [Console]::Out.Write($d.FileName) }";
        let out = std::process::Command::new("powershell").args(["-NoProfile", "-STA", "-Command", script]).creation_flags(0x0800_0000).output().ok()?;
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return if p.is_empty() { None } else { Some(p) };
    }
    #[allow(unreachable_code)]
    None
}
