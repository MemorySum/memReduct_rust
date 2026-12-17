//! "Load on system startup" through the per-user Run key.

use crate::skipuac;
use crate::util::to_wide;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "Mem Reduct";

fn open_run_key(write: bool) -> Result<HKEY, String> {
    let subkey = to_wide(RUN_KEY);
    let access = if write {
        KEY_SET_VALUE | KEY_QUERY_VALUE
    } else {
        KEY_QUERY_VALUE
    };
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: the output pointer refers to a local that outlives the call.
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, access, &mut key) };
    if status != ERROR_SUCCESS {
        return Err(format!("RegOpenKeyExW failed (error {status})"));
    }
    Ok(key)
}

/// Is there a startup entry for this application?
pub fn is_enabled() -> bool {
    let Ok(key) = open_run_key(false) else {
        return false;
    };
    let name = to_wide(VALUE_NAME);
    let mut data_type: u32 = 0;
    let mut size: u32 = 0;
    // SAFETY: null data buffer with a size query is the documented way to
    // test for a value's existence.
    let status = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            &mut data_type,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    unsafe {
        RegCloseKey(key);
    }
    status == ERROR_SUCCESS
}

/// Create or remove the startup entry. When the UAC-skip task exists the
/// entry launches through the task so the app starts elevated.
pub fn set_enabled(enable: bool, via_task: bool) -> Result<(), String> {
    let key = open_run_key(true)?;
    let name = to_wide(VALUE_NAME);
    let result = if enable {
        let command = if via_task && skipuac::is_enabled() {
            format!("schtasks.exe /Run /TN \"{}\"", skipuac::TASK_NAME)
        } else {
            format!("\"{}\"", crate::util::exe_path().display())
        };
        let value = to_wide(&command);
        // SAFETY: byte length includes the terminating NUL, as REG_SZ wants.
        let status = unsafe {
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                value.as_ptr() as *const u8,
                (value.len() * std::mem::size_of::<u16>()) as u32,
            )
        };
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("RegSetValueExW failed (error {status})"))
        }
    } else {
        // SAFETY: deleting a value that may not exist is harmless.
        let status = unsafe { RegDeleteValueW(key, name.as_ptr()) };
        if status == ERROR_SUCCESS || status == 2 {
            Ok(())
        } else {
            Err(format!("RegDeleteValueW failed (error {status})"))
        }
    };
    unsafe {
        RegCloseKey(key);
    }
    result
}
