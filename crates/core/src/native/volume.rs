use crate::util::{from_wide, to_wide};
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, FindFirstVolumeW, FindNextVolumeW,
    FindVolumeClose, FlushFileBuffers, OPEN_EXISTING,
};

/// Flush the file cache of every mounted volume (the "modified file cache"
/// region of Mem Reduct). Returns how many volumes were flushed.
pub fn flush_volume_cache() -> Result<u32, String> {
    let mut buffer = [0u16; 64];
    // SAFETY: the buffer length is passed alongside the pointer.
    let search = unsafe { FindFirstVolumeW(buffer.as_mut_ptr(), buffer.len() as u32) };
    if search == INVALID_HANDLE_VALUE {
        return Err("FindFirstVolumeW failed".to_string());
    }

    let mut flushed = 0u32;
    loop {
        let name = from_wide(&buffer);
        // Volume names end in a backslash; the Win32 device namespace wants
        // the path without it (\\?\Volume{...}).
        let trimmed = name.trim_end_matches('\\');
        if !trimmed.is_empty() {
            let wide = to_wide(trimmed);
            // SAFETY: the handle is closed immediately after use.
            unsafe {
                let volume = CreateFileW(
                    wide.as_ptr(),
                    0x4000_0000, // GENERIC_WRITE
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    0,
                    std::ptr::null_mut(),
                );
                if volume != INVALID_HANDLE_VALUE {
                    if FlushFileBuffers(volume) != 0 {
                        flushed += 1;
                    }
                    CloseHandle(volume);
                }
            }
        }

        // SAFETY: the search handle stays valid until FindVolumeClose below.
        let more = unsafe { FindNextVolumeW(search, buffer.as_mut_ptr(), buffer.len() as u32) };
        if more == 0 {
            break;
        }
    }

    // SAFETY: closes the enumeration handle opened above.
    unsafe {
        FindVolumeClose(search);
    }
    Ok(flushed)
}
