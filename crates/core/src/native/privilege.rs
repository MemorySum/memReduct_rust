use crate::util::to_wide;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, FALSE};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, GetTokenInformation, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES,
    SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_ELEVATION, TOKEN_PRIVILEGES,
    TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const SE_INCREASE_QUOTA_NAME: &str = "SeIncreaseQuotaPrivilege";
const SE_PROFILE_SINGLE_PROCESS_NAME: &str = "SeProfileSingleProcessPrivilege";
const SE_DEBUG_NAME: &str = "SeDebugPrivilege";

/// Is the current process running with an elevated (administrator) token?
pub fn is_elevated() -> bool {
    // SAFETY: every handle opened here is closed on all paths.
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == FALSE {
            return false;
        }
        let mut elevation: TOKEN_ELEVATION = std::mem::zeroed();
        let mut ret_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        ) != FALSE;
        CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

fn enable_privilege(name: &str) -> Result<(), String> {
    let wide_name = to_wide(name);
    // SAFETY: the token handle is closed before returning; buffers are sized
    // exactly as the API expects.
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        ) == FALSE
        {
            return Err(format!("OpenProcessToken failed (error {})", GetLastError()));
        }

        let mut luid = std::mem::zeroed();
        if LookupPrivilegeValueW(std::ptr::null(), wide_name.as_ptr(), &mut luid) == FALSE {
            let err = GetLastError();
            CloseHandle(token);
            return Err(format!("LookupPrivilegeValue({name}) failed (error {err})"));
        }

        let privileges = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };

        let ok = AdjustTokenPrivileges(
            token,
            FALSE,
            &privileges,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        ) != FALSE;
        let err = GetLastError();
        CloseHandle(token);

        // ERROR_NOT_ALL_ASSIGNED (1300): the token does not hold the privilege.
        if !ok || err == 1300 {
            return Err(format!("cannot enable {name} (error {err})"));
        }
    }
    Ok(())
}

/// Enable the privileges the cleaning commands need. Returns the names that
/// could not be enabled, so the caller can report partial capability.
pub fn enable_privileges() -> Vec<String> {
    let mut failed = Vec::new();
    for name in [
        SE_INCREASE_QUOTA_NAME,
        SE_PROFILE_SINGLE_PROCESS_NAME,
        SE_DEBUG_NAME,
    ] {
        if let Err(_e) = enable_privilege(name) {
            failed.push(name.to_string());
        }
    }
    failed
}

/// Restart this executable through the UAC elevation prompt.
/// Returns true when the elevated instance was started.
///
/// The shell shows the prompt and pumps the message loop while it waits, so
/// the call runs on a thread of its own: pumping on the caller's thread would
/// re-enter its window procedure in the middle of the click handler. The
/// caller still waits for the answer, exactly as it did before.
pub fn relaunch_as_admin(args: Option<&str>) -> bool {
    let args = args.map(str::to_string);
    std::thread::spawn(move || relaunch(args.as_deref()))
        .join()
        .unwrap_or(false)
}

fn relaunch(args: Option<&str>) -> bool {
    let exe = to_wide(&crate::util::exe_path().to_string_lossy());
    let verb = to_wide("runas");
    let params = args.map(to_wide);
    let params_ptr = params
        .as_ref()
        .map(|p| p.as_ptr())
        .unwrap_or(std::ptr::null());

    // SAFETY: the structure is zeroed, cbSize is set, and all pointers refer
    // to NUL-terminated buffers that outlive the call. The apartment is this
    // thread's own; a non-negative result means it must be undone again.
    unsafe {
        let com = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = exe.as_ptr();
        info.lpParameters = params_ptr;
        info.nShow = SW_SHOWNORMAL;
        let ok = ShellExecuteExW(&mut info) != FALSE;
        if ok && !info.hProcess.is_null() {
            CloseHandle(info.hProcess);
        }
        if com >= 0 {
            CoUninitialize();
        }
        ok
    }
}
