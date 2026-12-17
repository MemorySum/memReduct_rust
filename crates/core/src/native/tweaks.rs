//! Memory management switches stored under
//! `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management`.
//! They only take effect after a reboot and are never changed automatically.

use crate::util::to_wide;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_DWORD, RegCloseKey,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};

const KEY_PATH: &str =
    "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management";

/// (value name, IDS key)
pub const TWEAKS: [(&str, &str); 4] = [
    ("ClearPageFileAtShutdown", "IDS_TWEAK_CLEARPAGEFILE"),
    ("LargeSystemCache", "IDS_TWEAK_LARGESYSTEMCACHE"),
    ("DisablePagingExecutive", "IDS_TWEAK_DISABLEPAGINGEXECUTIVE"),
    ("DisablePageCombining", "IDS_TWEAK_DISABLEPAGECOMBINING"),
];

fn open_key(write: bool) -> Result<HKEY, String> {
    let subkey = to_wide(KEY_PATH);
    let access = if write {
        KEY_SET_VALUE | KEY_QUERY_VALUE
    } else {
        KEY_QUERY_VALUE
    };
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: the output pointer refers to a local that outlives the call.
    let status = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, access, &mut key) };
    if status != ERROR_SUCCESS {
        return Err(format!("RegOpenKeyExW failed (error {status})"));
    }
    Ok(key)
}

/// Current value, or None when the value does not exist.
pub fn get(name: &str) -> Option<u32> {
    let key = open_key(false).ok()?;
    let value_name = to_wide(name);
    let mut data: u32 = 0;
    let mut data_type: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    // SAFETY: buffer and size describe the local u32 exactly.
    let status = unsafe {
        RegQueryValueExW(
            key,
            value_name.as_ptr(),
            std::ptr::null(),
            &mut data_type,
            &mut data as *mut u32 as *mut u8,
            &mut size,
        )
    };
    unsafe {
        RegCloseKey(key);
    }
    (status == ERROR_SUCCESS && data_type == REG_DWORD).then_some(data)
}

/// Current state of every tweak (missing values read as disabled).
pub fn states() -> Vec<(&'static str, bool)> {
    TWEAKS
        .iter()
        .map(|(name, _)| (*name, get(name).unwrap_or(0) != 0))
        .collect()
}

pub fn set(name: &str, enabled: bool) -> Result<(), String> {
    if !TWEAKS.iter().any(|(n, _)| *n == name) {
        return Err(format!("unknown tweak: {name}"));
    }
    let key = open_key(true)?;
    let value_name = to_wide(name);
    let data: u32 = enabled as u32;
    // SAFETY: REG_DWORD payload of exactly four bytes.
    let status = unsafe {
        RegSetValueExW(
            key,
            value_name.as_ptr(),
            0,
            REG_DWORD,
            &data as *const u32 as *const u8,
            std::mem::size_of::<u32>() as u32,
        )
    };
    unsafe {
        RegCloseKey(key);
    }
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("RegSetValueExW failed (error {status})"))
    }
}
