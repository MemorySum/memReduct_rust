//! Win32 helpers for the things GPUI does not expose on Windows: showing and
//! hiding the window, placing it, keeping it on top and giving it an icon.

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITORINFO, MONITOR_DEFAULTTONEAREST, MonitorFromWindow,
};
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetWindowLongW, HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, ICON_BIG,
    ICON_SMALL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_RESTORE, SW_SHOW,
    SendMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, WM_SETICON,
};

/// The native handle of a GPUI window, when the platform provides one.
pub fn hwnd(window: &Window) -> Option<HWND> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
        _ => None,
    }
}

pub fn show(hwnd: HWND, visible: bool) {
    // SAFETY: the handle comes from a live GPUI window.
    unsafe {
        if visible {
            ShowWindow(hwnd, SW_RESTORE);
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
        } else {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

/// Shows the window with the given client size, centred on its monitor.
///
/// GPUI only applies the bounds it was given when the window is created
/// visible: a window created hidden keeps the `CW_USEDEFAULT` geometry until
/// the platform activates it, which never happens when the window is shown
/// with a plain `ShowWindow`. The size is in logical pixels, so the window's
/// own DPI decides the device pixels.
pub fn show_centered(hwnd: HWND, logical_width: f32, logical_height: f32) {
    // SAFETY: the handle comes from a live GPUI window.
    unsafe {
        let dpi = GetDpiForWindow(hwnd).max(96);
        let scale = dpi as f32 / 96.0;
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;

        // The client size has to grow into a window rect, or the frame eats
        // part of the layout.
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: (logical_width * scale).round() as i32,
            bottom: (logical_height * scale).round() as i32,
        };
        AdjustWindowRectExForDpi(&mut rect, style, 0, ex_style, dpi);

        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;

        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let work = if GetMonitorInfoW(monitor, &mut info) != 0 {
            info.rcWork
        } else {
            RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            }
        };

        let x = work.left + (work.right - work.left - width) / 2;
        let y = work.top + (work.bottom - work.top - height) / 2;

        SetWindowPos(hwnd, HWND_TOP, x, y, width, height, SWP_NOACTIVATE);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
}

pub fn set_topmost(hwnd: HWND, on_top: bool) {
    let after = if on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
    // SAFETY: the handle comes from a live GPUI window; the position and size
    // are left untouched.
    unsafe {
        SetWindowPos(
            hwnd,
            after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Replaces the window icon with the tray artwork at a larger size.
///
/// # Safety
/// `hwnd` must belong to a live window.
pub unsafe fn set_icon(hwnd: HWND, rgba: &[u8], width: i32, height: i32) {
    let icon = memreduct_core::tray::create_icon(rgba, width, height);
    if icon != 0 {
        SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, icon);
        SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, icon);
    }
}
