//! Notification-area icon implemented directly on Shell_NotifyIcon, running
//! on its own thread with a private message loop so it never interferes with
//! the GUI event loop.

use crate::util::to_wide;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread::{self, JoinHandle};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIIF_NOSOUND, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DispatchMessageW, GetCursorPos, GetMessageW, HWND_MESSAGE, MF_CHECKED, MF_GRAYED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, RegisterClassExW, SetForegroundWindow,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_CONTEXTMENU,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_MBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSEXW,
};

const TRAY_ID: u32 = 1337;
const WM_TRAY: u32 = WM_APP + 10;
const WM_APPLY: u32 = WM_APP + 11;
const WM_QUIT: u32 = 0x0012;

/// Command identifiers used by the menu model.
pub const CMD_SHOW: u32 = 1;
pub const CMD_CLEAN: u32 = 2;
pub const CMD_SETTINGS: u32 = 3;
pub const CMD_WEBSITE: u32 = 4;
pub const CMD_ABOUT: u32 = 5;
pub const CMD_EXIT: u32 = 6;
pub const CMD_TOGGLE_AUTOREDUCT: u32 = 7;
pub const CMD_TOGGLE_INTERVAL: u32 = 8;
/// Base for per-region commands: CMD_REGION_BASE + region bit.
pub const CMD_REGION_BASE: u32 = 100;

#[derive(Clone, Debug)]
pub enum MenuEntry {
    Item {
        id: u32,
        text: String,
        checked: bool,
        enabled: bool,
    },
    Separator,
    Submenu {
        text: String,
        items: Vec<MenuEntry>,
    },
}

impl MenuEntry {
    pub fn item(id: u32, text: impl Into<String>) -> Self {
        Self::Item {
            id,
            text: text.into(),
            checked: false,
            enabled: true,
        }
    }

    pub fn check(id: u32, text: impl Into<String>, checked: bool) -> Self {
        Self::Item {
            id,
            text: text.into(),
            checked,
            enabled: true,
        }
    }
}

/// Events sent from the tray thread to the application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    LeftClick,
    LeftDoubleClick,
    MiddleClick,
    Menu(u32),
}

enum TrayMsg {
    SetIcon {
        rgba: Vec<u8>,
        width: i32,
        height: i32,
    },
    SetTooltip(String),
    SetMenu(Vec<MenuEntry>),
    Balloon {
        title: String,
        text: String,
        sound: bool,
    },
    Quit,
}

struct ThreadState {
    rx: Receiver<TrayMsg>,
    events: Sender<TrayEvent>,
    hwnd: isize,
    icon: isize,
    menu: Vec<MenuEntry>,
}

static STATE: OnceLock<Mutex<ThreadState>> = OnceLock::new();

fn copy_wide(dst: &mut [u16], src: &str) {
    let units: Vec<u16> = src.encode_utf16().take(dst.len().saturating_sub(1)).collect();
    dst[..units.len()].copy_from_slice(&units);
    if units.len() < dst.len() {
        dst[units.len()] = 0;
    }
}

/// Builds a 32-bpp `HICON` from the RGBA pixels `icon::render` produced.
///
/// # Safety
/// The caller owns the returned handle and must destroy it with `DestroyIcon`.
pub unsafe fn create_icon(rgba: &[u8], width: i32, height: i32) -> isize {
    let mask_stride = ((width + 31) / 32) * 4;
    let mut and_bits = vec![0u8; (mask_stride * height) as usize];
    let mut xor_bits = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let src = ((y * width + x) * 4) as usize;
            // CreateIcon consumes the rows in the order icon::render produced
            // them; flipping them here turns the digits upside down.
            let row = y;
            let dst = ((row * width + x) * 4) as usize;
            xor_bits[dst] = rgba[src + 2];
            xor_bits[dst + 1] = rgba[src + 1];
            xor_bits[dst + 2] = rgba[src];
            xor_bits[dst + 3] = rgba[src + 3];
            if rgba[src + 3] == 0 {
                let byte = (row * mask_stride + x / 8) as usize;
                and_bits[byte] |= 0x80 >> (x % 8);
            }
        }
    }
    CreateIcon(
        std::ptr::null_mut(),
        width,
        height,
        1,
        32,
        and_bits.as_ptr(),
        xor_bits.as_ptr(),
    ) as isize
}

unsafe fn build_menu(entries: &[MenuEntry], commands: &mut Vec<u32>) -> isize {
    let menu = CreatePopupMenu() as isize;
    for entry in entries {
        match entry {
            MenuEntry::Separator => {
                AppendMenuW(menu as _, MF_SEPARATOR, 0, std::ptr::null());
            }
            MenuEntry::Item {
                id,
                text,
                checked,
                enabled,
            } => {
                let mut flags = MF_STRING;
                if *checked {
                    flags |= MF_CHECKED;
                }
                if !*enabled {
                    flags |= MF_GRAYED;
                }
                commands.push(*id);
                let wide = to_wide(text);
                AppendMenuW(menu as _, flags, commands.len(), wide.as_ptr());
            }
            MenuEntry::Submenu { text, items } => {
                let sub = build_menu(items, commands);
                let wide = to_wide(text);
                AppendMenuW(menu as _, MF_STRING | MF_POPUP, sub as usize, wide.as_ptr());
            }
        }
    }
    menu
}

unsafe fn show_menu(hwnd: HWND, entries: &[MenuEntry], events: &Sender<TrayEvent>) {
    let mut commands = Vec::new();
    let menu = build_menu(entries, &mut commands);
    let mut pt: POINT = std::mem::zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let choice = TrackPopupMenu(
        menu as _,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        hwnd,
        std::ptr::null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu as _);
    if choice > 0 {
        if let Some(id) = commands.get(choice as usize - 1) {
            let _ = events.send(TrayEvent::Menu(*id));
        }
    }
}

unsafe fn apply_messages(st: &mut ThreadState) {
    while let Ok(msg) = st.rx.try_recv() {
        match msg {
            TrayMsg::SetIcon {
                rgba,
                width,
                height,
            } => {
                let new_icon = create_icon(&rgba, width, height);
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = st.hwnd as HWND;
                nid.uID = TRAY_ID;
                nid.uFlags = NIF_ICON;
                nid.hIcon = new_icon as _;
                if Shell_NotifyIconW(NIM_MODIFY, &nid) != 0 {
                    if st.icon != 0 {
                        DestroyIcon(st.icon as _);
                    }
                    st.icon = new_icon;
                } else {
                    DestroyIcon(new_icon as _);
                }
            }
            TrayMsg::SetTooltip(text) => {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = st.hwnd as HWND;
                nid.uID = TRAY_ID;
                nid.uFlags = NIF_TIP;
                copy_wide(&mut nid.szTip, &text);
                Shell_NotifyIconW(NIM_MODIFY, &nid);
            }
            TrayMsg::SetMenu(entries) => {
                st.menu = entries;
            }
            TrayMsg::Balloon { title, text, sound } => {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = st.hwnd as HWND;
                nid.uID = TRAY_ID;
                nid.uFlags = NIF_INFO;
                copy_wide(&mut nid.szInfoTitle, &title);
                copy_wide(&mut nid.szInfo, &text);
                nid.dwInfoFlags = NIIF_INFO | if sound { 0 } else { NIIF_NOSOUND };
                Shell_NotifyIconW(NIM_MODIFY, &nid);
            }
            TrayMsg::Quit => {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = st.hwnd as HWND;
                nid.uID = TRAY_ID;
                Shell_NotifyIconW(NIM_DELETE, &nid);
                if st.icon != 0 {
                    DestroyIcon(st.icon as _);
                    st.icon = 0;
                }
                PostMessageW(st.hwnd as HWND, WM_QUIT, 0, 0);
            }
        }
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            let event = (lparam & 0xFFFF) as u32;
            let Some(lock) = STATE.get() else {
                return 0;
            };
            let (menu, events) = {
                let st = lock.lock().unwrap();
                (st.menu.clone(), st.events.clone())
            };
            match event {
                WM_LBUTTONUP => {
                    let _ = events.send(TrayEvent::LeftClick);
                }
                WM_LBUTTONDBLCLK => {
                    let _ = events.send(TrayEvent::LeftDoubleClick);
                }
                WM_MBUTTONUP => {
                    let _ = events.send(TrayEvent::MiddleClick);
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    show_menu(hwnd, &menu, &events);
                }
                _ => {}
            }
            0
        }
        WM_APPLY => {
            if let Some(lock) = STATE.get() {
                let mut st = lock.lock().unwrap();
                apply_messages(&mut st);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn tray_thread(
    rx: Receiver<TrayMsg>,
    events: Sender<TrayEvent>,
    ready: Sender<Result<isize, String>>,
) {
    // SAFETY: plain Win32 window creation on this thread; every handle is
    // released before the thread ends.
    unsafe {
        let class_name = to_wide(&format!("MemReductTray_{}", std::process::id()));
        let instance = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance as _,
            lpszClassName: class_name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            std::ptr::null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            instance as _,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            let _ = ready.send(Err("CreateWindowExW failed".to_string()));
            return;
        }

        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_ID;
        nid.uFlags = NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        copy_wide(&mut nid.szTip, crate::APP_NAME);
        if Shell_NotifyIconW(NIM_ADD, &nid) == 0 {
            let _ = ready.send(Err("Shell_NotifyIconW(NIM_ADD) failed".to_string()));
            return;
        }

        let _ = STATE.set(Mutex::new(ThreadState {
            rx,
            events,
            hwnd: hwnd as isize,
            icon: 0,
            menu: Vec::new(),
        }));
        let _ = ready.send(Ok(hwnd as isize));

        let mut msg: MSG = std::mem::zeroed();
        loop {
            let result = GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
            if result == 0 || result == -1 {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Owns the tray thread. Dropping it removes the icon and stops the thread.
pub struct TrayHandle {
    tx: Sender<TrayMsg>,
    hwnd: isize,
    thread: Option<JoinHandle<()>>,
}

impl TrayHandle {
    pub fn spawn(events: Sender<TrayEvent>) -> Result<Self, String> {
        let (tx, rx) = channel();
        let (ready_tx, ready_rx) = channel();
        let thread = thread::Builder::new()
            .name("tray".to_string())
            .spawn(move || tray_thread(rx, events, ready_tx))
            .map_err(|e| e.to_string())?;

        match ready_rx.recv() {
            Ok(Ok(hwnd)) => Ok(Self {
                tx,
                hwnd,
                thread: Some(thread),
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("tray thread exited unexpectedly".to_string()),
        }
    }

    fn post(&self, msg: TrayMsg) {
        if self.tx.send(msg).is_ok() {
            // SAFETY: hwnd belongs to the tray thread and stays valid until
            // the handle is dropped.
            unsafe {
                PostMessageW(self.hwnd as HWND, WM_APPLY, 0, 0);
            }
        }
    }

    /// Replace the icon; rgba holds width * height * 4 bytes, top-down.
    pub fn set_icon(&self, rgba: Vec<u8>, width: i32, height: i32) {
        self.post(TrayMsg::SetIcon {
            rgba,
            width,
            height,
        });
    }

    pub fn set_tooltip(&self, text: impl Into<String>) {
        self.post(TrayMsg::SetTooltip(text.into()));
    }

    pub fn set_menu(&self, entries: Vec<MenuEntry>) {
        self.post(TrayMsg::SetMenu(entries));
    }

    pub fn show_balloon(&self, title: impl Into<String>, text: impl Into<String>, sound: bool) {
        self.post(TrayMsg::Balloon {
            title: title.into(),
            text: text.into(),
            sound,
        });
    }
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        self.post(TrayMsg::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
