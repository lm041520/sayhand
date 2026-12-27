//! Lightweight Win32 desktop state sensor (< 1 ms): active window title/process/elevation,
//! current IME (Chinese vs English), and visible taskbar windows. Pure read-only context for the vision model.
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{
    OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowTextW,
    GetWindowThreadProcessId, GW_OWNER, IsIconic, IsWindowVisible, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, PWSTR};

const WM_IME_CONTROL: u32 = 0x0283;
const IMC_GETCONVERSIONMODE: usize = 0x0001;
const IMC_GETOPENSTATUS: usize = 0x0005;
const IME_CMODE_NATIVE: usize = 0x0001;

#[link(name = "imm32")]
unsafe extern "system" {
    fn ImmGetDefaultIMEWnd(hwnd: HWND) -> HWND;
}

fn clip(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if n <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..n as usize]).trim().to_string()
}

fn process_info(pid: u32) -> (String, bool) {
    if pid == 0 {
        return (String::new(), false);
    }
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            // Access denied on limited info usually means protected/elevated process.
            return (String::new(), true);
        };
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let name = if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            full.rsplit(['\\', '/']).next().unwrap_or("").to_string()
        } else {
            String::new()
        };
        let mut elevated = false;
        let mut tok = windows::Win32::Foundation::HANDLE::default();
        if OpenProcessToken(h, TOKEN_QUERY, &mut tok).is_ok() {
            let mut elev = TOKEN_ELEVATION::default();
            let mut ret = 0u32;
            if GetTokenInformation(tok, TokenElevation, Some((&mut elev as *mut TOKEN_ELEVATION).cast()), size_of::<TOKEN_ELEVATION>() as u32, &mut ret).is_ok() {
                elevated = elev.TokenIsElevated != 0;
            }
            let _ = CloseHandle(tok);
        }
        let _ = CloseHandle(h);
        (name, elevated)
    }
}

fn ime_mode(hwnd: HWND, tid: u32) -> &'static str {
    unsafe {
        let hkl = GetKeyboardLayout(tid);
        let lang = (hkl.0 as usize) & 0xFFFF;
        // Primary language IDs: 0x04 Chinese, 0x11 Japanese, 0x12 Korean
        let is_cjk_layout = matches!(lang & 0x3FF, 0x04 | 0x11 | 0x12);
        if !is_cjk_layout {
            return "EN";
        }
        let ime = ImmGetDefaultIMEWnd(hwnd);
        if ime.0.is_null() {
            return if (lang & 0x3FF) == 0x04 { "中文" } else { "EN" };
        }
        let mut open: usize = 0;
        let ok_open = SendMessageTimeoutW(ime, WM_IME_CONTROL, WPARAM(IMC_GETOPENSTATUS), LPARAM(0), SMTO_ABORTIFHUNG, 25, Some(&mut open)).0 != 0;
        if ok_open && open == 0 {
            return "EN";
        }
        let mut mode: usize = 0;
        let ok_mode = SendMessageTimeoutW(ime, WM_IME_CONTROL, WPARAM(IMC_GETCONVERSIONMODE), LPARAM(0), SMTO_ABORTIFHUNG, 25, Some(&mut mode)).0 != 0;
        if ok_mode {
            if (mode & IME_CMODE_NATIVE) != 0 {
                return "中文";
            }
            return "EN";
        }
        if open != 0 { "中文" } else { "EN" }
    }
}

struct EnumCtx {
    fg: HWND,
    self_pid: u32,
    out: Vec<String>,
}

unsafe extern "system" fn collect_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(lparam.0 as *mut EnumCtx) };
    if ctx.out.len() >= 8 {
        return BOOL(0);
    }
    if hwnd == ctx.fg {
        return BOOL(1);
    }
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0)) != 0 {
            return BOOL(1);
        }
        if GetWindow(hwnd, GW_OWNER).ok().is_some_and(|o| !o.0.is_null()) {
            return BOOL(1);
        }
        let title = window_title(hwnd);
        if title.is_empty() || title == "Program Manager" || title == "Sayhand" {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == ctx.self_pid {
            return BOOL(1);
        }
        let (proc_name, _) = process_info(pid);
        let min_tag = if IsIconic(hwnd).as_bool() { " [min]" } else { "" };
        let entry = if proc_name.is_empty() {
            format!("\"{}\"{min_tag}", clip(&title, 36))
        } else {
            format!("\"{}\" ({proc_name}){min_tag}", clip(&title, 36))
        };
        if !ctx.out.contains(&entry) {
            ctx.out.push(entry);
        }
    }
    BOOL(1)
}

/// Concise desktop snapshot appended to the vision model's state line.
pub fn summary() -> String {
    if cfg!(test) {
        return String::new();
    }
    unsafe {
        let fg = GetForegroundWindow();
        let mut fg_pid = 0u32;
        let tid = if fg.0.is_null() { 0 } else { GetWindowThreadProcessId(fg, Some(&mut fg_pid)) };
        let fg_title = if fg.0.is_null() { String::new() } else { window_title(fg) };
        let (fg_proc, fg_admin) = process_info(fg_pid);
        let ime = if fg.0.is_null() { "EN" } else { ime_mode(fg, tid) };

        let mut ctx = EnumCtx { fg, self_pid: std::process::id(), out: Vec::with_capacity(8) };
        let _ = EnumWindows(Some(collect_window), LPARAM((&mut ctx as *mut EnumCtx) as isize));

        let mut parts = Vec::new();
        if !fg_title.is_empty() || !fg_proc.is_empty() {
            let admin = if fg_admin { " [admin]" } else { "" };
            let who = match (fg_title.is_empty(), fg_proc.is_empty()) {
                (false, false) => format!("\"{}\" ({fg_proc}){admin}", clip(&fg_title, 48)),
                (false, true) => format!("\"{}\"{admin}", clip(&fg_title, 48)),
                (true, false) => format!("({fg_proc}){admin}"),
                (true, true) => "desktop".into(),
            };
            parts.push(format!("Active window: {who}"));
        }
        parts.push(format!("IME: {ime}"));
        if !ctx.out.is_empty() {
            parts.push(format!("Other open windows: {}", ctx.out.join(", ")));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!("\nDesktop state: {}.", parts.join(" | "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_handles_unicode_cleanly() {
        assert_eq!(clip("你好世界", 10), "你好世界");
        assert_eq!(clip("一二三四五六七八九十", 5), "一二三四…");
    }
}
