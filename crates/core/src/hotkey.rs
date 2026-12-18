//! Global hotkeys through RegisterHotKey on a dedicated thread.
//!
//! Hotkeys use the original Mem Reduct encoding: the low byte is the virtual
//! key and the high byte holds HOTKEYF_SHIFT (1), HOTKEYF_CONTROL (2) and
//! HOTKEYF_ALT (4).

use std::sync::mpsc::{channel, Sender};
use std::thread::{self, JoinHandle};

use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, PostThreadMessageW, TranslateMessage, WM_APP, WM_HOTKEY,
};

const WM_COMMAND: u32 = WM_APP + 20;

enum HotkeyMsg {
    Register {
        id: u32,
        hotkey: u32,
        reply: Sender<bool>,
    },
    UnregisterAll,
    Quit,
}

/// Win32 modifier flags for an encoded hotkey.
pub fn hotkey_modifiers(hotkey: u32) -> u32 {
    let flags = (hotkey >> 8) & 0xFF;
    let mut mods = MOD_NOREPEAT;
    if flags & 1 != 0 {
        mods |= MOD_SHIFT;
    }
    if flags & 2 != 0 {
        mods |= MOD_CONTROL;
    }
    if flags & 4 != 0 {
        mods |= MOD_ALT;
    }
    mods
}

pub fn hotkey_virtual_key(hotkey: u32) -> u32 {
    hotkey & 0xFF
}

/// Encode modifiers and a virtual key the way Mem Reduct stores them.
pub fn encode_hotkey(shift: bool, ctrl: bool, alt: bool, vk: u32) -> u32 {
    let mut flags = 0u32;
    if shift {
        flags |= 1;
    }
    if ctrl {
        flags |= 2;
    }
    if alt {
        flags |= 4;
    }
    (flags << 8) | (vk & 0xFF)
}

fn key_name(vk: u32) -> String {
    match vk {
        0x20 => "Space".to_string(),
        0x0D => "Enter".to_string(),
        0x1B => "Esc".to_string(),
        0x09 => "Tab".to_string(),
        0x08 => "Backspace".to_string(),
        0x2E => "Delete".to_string(),
        0x2D => "Insert".to_string(),
        0x24 => "Home".to_string(),
        0x23 => "End".to_string(),
        0x21 => "PageUp".to_string(),
        0x22 => "PageDown".to_string(),
        0x25 => "Left".to_string(),
        0x26 => "Up".to_string(),
        0x27 => "Right".to_string(),
        0x28 => "Down".to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        0x30..=0x39 => char::from(vk as u8).to_string(),
        0x41..=0x5A => char::from(vk as u8).to_string(),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x6A => "Num*".to_string(),
        0x6B => "Num+".to_string(),
        0x6D => "Num-".to_string(),
        0x6E => "Num.".to_string(),
        0x6F => "Num/".to_string(),
        _ => format!("VK 0x{vk:02X}"),
    }
}

/// Human readable form, e.g. Ctrl+Alt+F1.
pub fn format_hotkey(hotkey: u32) -> String {
    if hotkey == 0 {
        return String::new();
    }
    let flags = (hotkey >> 8) & 0xFF;
    let mut parts = Vec::new();
    if flags & 2 != 0 {
        parts.push("Ctrl".to_string());
    }
    if flags & 4 != 0 {
        parts.push("Alt".to_string());
    }
    if flags & 1 != 0 {
        parts.push("Shift".to_string());
    }
    parts.push(key_name(hotkey_virtual_key(hotkey)));
    parts.join("+")
}

/// Owns the hotkey thread. Pressed hotkeys are reported by id on the channel
/// given to spawn.
pub struct HotkeyHandle {
    tx: Sender<HotkeyMsg>,
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl HotkeyHandle {
    pub fn spawn(events: Sender<u32>) -> std::io::Result<Self> {
        let (tx, rx) = channel::<HotkeyMsg>();
        let (ready_tx, ready_rx) = channel::<u32>();
        let thread = thread::Builder::new()
            .name("hotkey".to_string())
            .spawn(move || {
                // SAFETY: the message loop runs entirely on this thread.
                unsafe {
                    let thread_id = GetCurrentThreadId();
                    let _ = ready_tx.send(thread_id);
                    let mut registered: Vec<i32> = Vec::new();
                    let mut msg: MSG = std::mem::zeroed();
                    loop {
                        let result = GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
                        if result == 0 || result == -1 {
                            break;
                        }
                        match msg.message {
                            WM_HOTKEY => {
                                let _ = events.send(msg.wParam as u32);
                            }
                            WM_COMMAND => {
                                let mut quit = false;
                                while let Ok(command) = rx.try_recv() {
                                    match command {
                                        HotkeyMsg::Register { id, hotkey, reply } => {
                                            if registered.contains(&(id as i32)) {
                                                UnregisterHotKey(std::ptr::null_mut(), id as i32);
                                            }
                                            let ok = RegisterHotKey(
                                                std::ptr::null_mut(),
                                                id as i32,
                                                hotkey_modifiers(hotkey),
                                                hotkey_virtual_key(hotkey),
                                            ) != 0;
                                            if ok {
                                                registered.push(id as i32);
                                            }
                                            let _ = reply.send(ok);
                                        }
                                        HotkeyMsg::UnregisterAll => {
                                            for id in registered.drain(..) {
                                                UnregisterHotKey(std::ptr::null_mut(), id);
                                            }
                                        }
                                        HotkeyMsg::Quit => quit = true,
                                    }
                                }
                                if quit {
                                    for id in registered.drain(..) {
                                        UnregisterHotKey(std::ptr::null_mut(), id);
                                    }
                                    break;
                                }
                            }
                            _ => {
                                TranslateMessage(&msg);
                                DispatchMessageW(&msg);
                            }
                        }
                    }
                }
            })?;

        let thread_id = ready_rx
            .recv()
            .map_err(|_| std::io::Error::other("hotkey thread exited unexpectedly"))?;
        Ok(Self {
            tx,
            thread_id,
            thread: Some(thread),
        })
    }

    fn post(&self, msg: HotkeyMsg) {
        if self.tx.send(msg).is_ok() {
            // SAFETY: the thread id belongs to the loop started in spawn.
            unsafe {
                PostThreadMessageW(self.thread_id, WM_COMMAND, 0, 0);
            }
        }
    }

    /// Register (or replace) the hotkey id. Returns false when another
    /// application already owns the combination.
    pub fn register(&self, id: u32, hotkey: u32) -> bool {
        let (reply_tx, reply_rx) = channel();
        self.post(HotkeyMsg::Register {
            id,
            hotkey,
            reply: reply_tx,
        });
        reply_rx.recv().unwrap_or(false)
    }

    pub fn unregister_all(&self) {
        self.post(HotkeyMsg::UnregisterAll);
    }
}

impl Drop for HotkeyHandle {
    fn drop(&mut self) {
        self.post(HotkeyMsg::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_hotkey_is_ctrl_f1() {
        let hotkey = crate::settings::DEFAULT_HOTKEY_CLEAN;
        assert_eq!(hotkey_virtual_key(hotkey), 0x70, "the key has to be VK_F1");
        assert_eq!(hotkey_modifiers(hotkey), MOD_CONTROL | MOD_NOREPEAT);
        assert_eq!(format_hotkey(hotkey), "Ctrl+F1");
    }

    #[test]
    fn encoding_and_decoding_agree() {
        for (shift, ctrl, alt, vk) in [
            (false, false, false, 0x70),
            (true, false, false, 0x41),
            (false, true, false, 0x70),
            (false, false, true, 0x20),
            (true, true, true, 0x0D),
        ] {
            let hotkey = encode_hotkey(shift, ctrl, alt, vk);
            assert_eq!(hotkey_virtual_key(hotkey), vk);
            let mods = hotkey_modifiers(hotkey);
            assert_eq!(mods & MOD_SHIFT != 0, shift);
            assert_eq!(mods & MOD_CONTROL != 0, ctrl);
            assert_eq!(mods & MOD_ALT != 0, alt);
            assert_ne!(
                mods & MOD_NOREPEAT,
                0,
                "a held key must not repeat the cleaning"
            );
        }
    }

    #[test]
    fn only_the_low_byte_of_the_key_is_kept() {
        assert_eq!(hotkey_virtual_key(encode_hotkey(false, false, false, 0x1_41)), 0x41);
        assert_eq!(hotkey_modifiers(0), MOD_NOREPEAT);
    }

    #[test]
    fn the_label_reads_like_a_shortcut() {
        assert_eq!(format_hotkey(0), "");
        assert_eq!(format_hotkey(encode_hotkey(false, true, false, 0x70)), "Ctrl+F1");
        assert_eq!(
            format_hotkey(encode_hotkey(false, true, true, 0x70)),
            "Ctrl+Alt+F1"
        );
        assert_eq!(
            format_hotkey(encode_hotkey(true, true, true, 0x41)),
            "Ctrl+Alt+Shift+A"
        );
        assert_eq!(format_hotkey(encode_hotkey(false, false, false, 0x20)), "Space");
        assert_eq!(format_hotkey(encode_hotkey(false, false, false, 0x0D)), "Enter");
        assert_eq!(format_hotkey(encode_hotkey(false, false, false, 0x09)), "Tab");
        assert_eq!(format_hotkey(encode_hotkey(false, false, false, 0x08)), "Backspace");
        assert_eq!(format_hotkey(encode_hotkey(false, false, false, 0x2E)), "Delete");
        assert_eq!(format_hotkey(encode_hotkey(false, false, false, 0x24)), "Home");
        assert_eq!(format_hotkey(encode_hotkey(false, false, false, 0x35)), "5");
        assert_eq!(format_hotkey(encode_hotkey(false, false, false, 0x60)), "Num0");
        assert_eq!(format_hotkey(encode_hotkey(false, false, false, 0x6A)), "Num*");
        assert_eq!(format_hotkey(encode_hotkey(false, false, false, 0x1B)), "Esc");
        assert_eq!(format_hotkey(encode_hotkey(false, false, false, 0x2F)), "VK 0x2F");
    }

    #[test]
    fn the_function_keys_are_numbered_from_f1() {
        for (vk, expected) in [(0x70, "F1"), (0x71, "F2"), (0x7B, "F12"), (0x87, "F24")] {
            assert_eq!(format_hotkey(encode_hotkey(false, false, false, vk)), expected);
        }
    }
}
