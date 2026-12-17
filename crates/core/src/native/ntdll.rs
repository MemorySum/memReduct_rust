//! Minimal hand-written bindings for the undocumented parts of ntdll that
//! Mem Reduct relies on. Everything else goes through `windows-sys`.

use std::ffi::c_void;

pub type NtStatus = i32;

pub const STATUS_SUCCESS: NtStatus = 0;

// SYSTEM_INFORMATION_CLASS values (ntifs.h / Geoff Chappell's catalogue).
pub const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 0x50;
pub const SYSTEM_FILECACHE_INFORMATION: u32 = 0x15;
pub const SYSTEM_FILECACHE_INFORMATION_EX: u32 = 0x97;
pub const SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION: u32 = 0x82;
pub const SYSTEM_REGISTRY_RECONCILIATION_INFORMATION: u32 = 0x9B;

// SYSTEM_MEMORY_LIST_COMMAND
pub const MEMORY_EMPTY_WORKING_SETS: u32 = 2;
pub const MEMORY_FLUSH_MODIFIED_LIST: u32 = 3;
pub const MEMORY_PURGE_STANDBY_LIST: u32 = 4;
pub const MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST: u32 = 5;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemFileCacheInformation {
    pub current_size: usize,
    pub peak_size: usize,
    pub page_fault_count: usize,
    pub minimum_working_set: usize,
    pub maximum_working_set: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MemoryCombineInformationEx {
    pub handle: isize,
    pub pages_combined: usize,
    pub flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemMemoryListInformation {
    pub zero_page_count: usize,
    pub free_page_count: usize,
    pub modified_page_count: usize,
    pub modified_no_write_page_count: usize,
    pub bad_page_count: usize,
    pub page_count_by_priority: [usize; 8],
    pub repurposed_pages_by_priority: [usize; 8],
    pub modified_page_count_page_file: usize,
}

#[repr(C)]
pub struct OsVersionInfoW {
    pub os_version_info_size: u32,
    pub major_version: u32,
    pub minor_version: u32,
    pub build_number: u32,
    pub platform_id: u32,
    pub csd_version: [u16; 128],
}

#[link(name = "ntdll")]
extern "system" {
    pub fn NtSetSystemInformation(
        system_information_class: u32,
        system_information: *mut c_void,
        system_information_length: u32,
    ) -> NtStatus;

    pub fn NtQuerySystemInformation(
        system_information_class: u32,
        system_information: *mut c_void,
        system_information_length: u32,
        return_length: *mut u32,
    ) -> NtStatus;

    pub fn RtlGetVersion(version_information: *mut OsVersionInfoW) -> NtStatus;
}

/// Real OS version, unaffected by the application compatibility shims that
/// hide Windows 10/11 from `GetVersionEx`.
pub fn os_version() -> (u32, u32, u32) {
    let mut info = OsVersionInfoW {
        os_version_info_size: std::mem::size_of::<OsVersionInfoW>() as u32,
        major_version: 0,
        minor_version: 0,
        build_number: 0,
        platform_id: 0,
        csd_version: [0; 128],
    };
    // SAFETY: the struct is fully initialised and its size is declared.
    let status = unsafe { RtlGetVersion(&mut info) };
    if status != STATUS_SUCCESS {
        return (0, 0, 0);
    }
    (info.major_version, info.minor_version, info.build_number)
}

/// Short description for the NTSTATUS codes that show up in practice.
pub fn nt_status_message(status: NtStatus) -> String {
    let text = match status as u32 {
        0x0000_0000 => "success",
        0xC000_0001 => "unsuccessful",
        0xC000_0002 => "not implemented",
        0xC000_0004 => "information length mismatch",
        0xC000_000D => "invalid parameter",
        0xC000_0017 => "no memory",
        0xC000_0022 => "access denied",
        0xC000_0061 => "privilege not held",
        0xC000_00BB => "not supported",
        0xC000_0003 => "invalid info class",
        _ => "",
    };
    if text.is_empty() {
        format!("NTSTATUS 0x{:08X}", status as u32)
    } else {
        format!("{} (0x{:08X})", text, status as u32)
    }
}
