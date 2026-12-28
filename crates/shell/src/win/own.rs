//! What this build adds to `win.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Callback of our icon in the notification area.
pub(super) const ICON: u32 = WM_APP + 3;

/// The window of the settings is one like any other, so Windows does what it always does with windows.
pub(super) unsafe extern "system" fn desk(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    const FRAMES: usize = 7;
    unsafe {
        match m {
            WM_CLOSE => {
                push(Ev::Shut(id(h)));
                return LRESULT(0);
            }
            WM_SETCURSOR if l.0 as u32 & 0xffff == HTCLIENT => return proc(h, m, w, l),
            WM_SYSCOMMAND | WM_SYSKEYDOWN | WM_MOUSEACTIVATE | WM_SETCURSOR => {}
            WM_ENTERSIZEMOVE | WM_ENTERMENULOOP => {
                SetTimer(Some(h), FRAMES, 15, None);
            }
            WM_EXITSIZEMOVE | WM_EXITMENULOOP => {
                let _ = KillTimer(Some(h), FRAMES);
            }
            WM_TIMER if w.0 == FRAMES => pump(),
            WM_WINDOWPOSCHANGED if !IsIconic(h).as_bool() => {
                push(Ev::Desk(id(h)));
                pump();
            }
            WM_DPICHANGED => {
                let r = &*(l.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                return LRESULT(0);
            }
            WM_GETMINMAXINFO => {
                let k = GetDpiForWindow(h).max(96) as i32;
                (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 760 * k / 96, y: 520 * k / 96 };
                return LRESULT(0);
            }
            _ => return proc(h, m, w, l),
        }
        DefWindowProcW(h, m, w, l)
    }
}

pub(super) fn pump() {
    if let Some(f) = PUMP.get() {
        f();
    }
}

pub(super) const DESK: PCWSTR = w!("SmoothProSettings");

pub(super) fn own_icon() -> HICON {
    unsafe { GetModuleHandleW(None).and_then(|m| LoadIconW(Some(m.into()), PCWSTR(1 as _))).unwrap_or_default() }
}

/// Our icon in the notification area. Whoever keeps the icons may take long to answer, so nobody waits for it.
pub fn icon(host: isize, on: bool) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || unsafe {
        let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd(host), uID: 1, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP, uCallbackMessage: ICON, hIcon: own_icon(), ..Default::default() };
        for (to, from) in n.szTip.iter_mut().zip(smooth_core::APP.encode_utf16()) {
            *to = from;
        }
        let _ = Shell_NotifyIconW(if on { NIM_ADD } else { NIM_DELETE }, &n);
    })
}

/// The window of the settings, in the middle of the screen with the pointer. It is shown by `present`.
pub fn settings(title: &str, w: f32, h: f32) -> Result<isize> {
    unsafe {
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        let m = MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut info);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let k = dx as f32 / 96.0;
        let mut r = RECT { left: 0, top: 0, right: (w * k) as i32, bottom: (h * k) as i32 };
        let _ = AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WS_EX_APPWINDOW, dx);
        let area = info.rcWork;
        let (w, h) = ((r.right - r.left).min(area.right - area.left), (r.bottom - r.top).min(area.bottom - area.top));
        let (x, y) = ((area.left + area.right - w) / 2, (area.top + area.bottom - h) / 2);
        let hi = GetModuleHandleW(None)?;
        Ok(id(CreateWindowExW(WS_EX_APPWINDOW | WS_EX_NOREDIRECTIONBITMAP, DESK, &HSTRING::from(title), WS_OVERLAPPEDWINDOW, x, y, w, h, None, None, Some(hi.into()), None)?))
    }
}

/// Move a window to `left, top, width, height` if it is anywhere else. Returns whether it was.
pub fn put_back(h: isize, (x, y, w, t): (i32, i32, i32, i32)) -> bool {
    unsafe {
        let mut r = RECT::default();
        let astray = GetWindowRect(hwnd(h), &mut r).is_ok() && (r.left, r.top, r.right - r.left, r.bottom - r.top) != (x, y, w, t);
        if astray {
            let _ = SetWindowPos(hwnd(h), None, x, y, w, t, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        astray
    }
}

/// Windows has given one of the windows over the whole screen another size or place. Where the screens have changed as
/// well this comes to the same, and where they have not nobody else would say so.
pub(super) fn moved(h: HWND) {
    if unsafe { GetWindowLongW(h, GWL_STYLE) } as u32 & WS_POPUP.0 != 0 {
        push(Ev::Display);
    }
}

/// Where the inside of a window is, in pixels, and its scale.
pub fn inside(h: isize) -> (i32, i32, i32, i32, f32) {
    unsafe {
        let (mut r, mut at) = (RECT::default(), POINT::default());
        let _ = GetClientRect(hwnd(h), &mut r);
        let _ = ClientToScreen(hwnd(h), &mut at);
        (at.x, at.y, r.right.max(1), r.bottom.max(1), GetDpiForWindow(hwnd(h)).max(96) as f32 / 96.0)
    }
}

/// The title bar in the colours of what is below it.
pub fn caption(h: isize, dark: bool, back: smooth_core::color::Color, text: smooth_core::color::Color) {
    use windows::Win32::Graphics::Dwm::*;
    let rgb = |c: smooth_core::color::Color| [c.r, c.g, c.b].iter().rev().fold(0u32, |n, v| n << 8 | (v * 255.0).round() as u32);
    for (what, value) in [(DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32), (DWMWA_CAPTION_COLOR, rgb(back)), (DWMWA_TEXT_COLOR, rgb(text))] {
        unsafe {
            let _ = DwmSetWindowAttribute(hwnd(h), what, &value as *const _ as _, 4);
        }
    }
}

/// Show a window, also when it was minimised.
pub fn present(h: isize) {
    unsafe {
        let _ = ShowWindow(hwnd(h), if IsIconic(hwnd(h)).as_bool() { SW_RESTORE } else { SW_SHOW });
    }
}
