//! Console setup for the GUI binary.
//!
//! The GUI executable uses the Windows subsystem, so Windows gives it no
//! console: its standard handles are invalid and any print would panic. The
//! helpers here point those handles at a console (when a command-line switch
//! is forwarded) or at NUL (when the window is started).

use crate::util::to_wide;
use windows_sys::Win32::Foundation::{GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows_sys::Win32::System::Console::{
    AllocConsole, AttachConsole, SetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE,
    STD_OUTPUT_HANDLE,
};

/// Attach to the console of the process that started us, or create a new one,
/// and point the standard output and error handles at it.
pub fn attach_console() {
    // SAFETY: plain console setup; the handles stay owned by the process.
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            AllocConsole();
        }
        let handle = open_for_write("CONOUT$");
        if handle != INVALID_HANDLE_VALUE {
            SetStdHandle(STD_OUTPUT_HANDLE, handle);
            SetStdHandle(STD_ERROR_HANDLE, handle);
        }
    }
}

/// Point the standard output and error handles at NUL so printing cannot fail.
pub fn discard_output() {
    // SAFETY: same as above.
    unsafe {
        let handle = open_for_write("NUL");
        if handle != INVALID_HANDLE_VALUE {
            SetStdHandle(STD_OUTPUT_HANDLE, handle);
            SetStdHandle(STD_ERROR_HANDLE, handle);
        }
    }
}

unsafe fn open_for_write(path: &str) -> HANDLE {
    let wide = to_wide(path);
    CreateFileW(
        wide.as_ptr(),
        GENERIC_WRITE,
        FILE_SHARE_WRITE,
        std::ptr::null(),
        OPEN_EXISTING,
        0,
        std::ptr::null_mut(),
    )
}
