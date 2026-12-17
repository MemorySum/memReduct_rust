use super::ntdll::{self, NtStatus, STATUS_SUCCESS};
use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows_sys::Win32::System::SystemInformation::{
    GetSystemInfo, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO,
};

/// One usage row: total / used / free bytes plus a percentage.
#[derive(Clone, Copy, Debug, Default)]
pub struct MemoryRegion {
    pub total: u64,
    pub used: u64,
    pub free: u64,
    pub percent: u32,
    pub percent_f: f64,
}

impl MemoryRegion {
    fn new(total: u64, free: u64) -> Self {
        let used = total.saturating_sub(free);
        let percent_f = if total == 0 {
            0.0
        } else {
            used as f64 * 100.0 / total as f64
        };
        Self {
            total,
            used,
            free,
            percent: (percent_f + 0.5) as u32,
            percent_f,
        }
    }
}

/// Page list sizes in bytes, from `NtQuerySystemInformation`.
#[derive(Clone, Copy, Debug, Default)]
pub struct MemoryLists {
    pub zeroed: u64,
    pub free: u64,
    pub modified: u64,
    pub modified_no_write: u64,
    pub standby: u64,
    pub standby_low_priority: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MemoryInfo {
    pub physical: MemoryRegion,
    pub pagefile: MemoryRegion,
    pub system_cache: MemoryRegion,
    pub lists: Option<MemoryLists>,
}

fn page_size() -> u64 {
    // SAFETY: SYSTEM_INFO is plain data and GetSystemInfo fills it completely.
    let info = unsafe {
        let mut info: SYSTEM_INFO = std::mem::zeroed();
        GetSystemInfo(&mut info);
        info
    };
    info.dwPageSize as u64
}

fn system_cache_size() -> Option<u64> {
    // System cache working set, in pages, from the documented performance
    // information call.
    let mut perf: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
    perf.cb = std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32;
    let cb = perf.cb;
    // SAFETY: cb is set to the structure size as the API requires.
    let ok = unsafe { GetPerformanceInfo(&mut perf, cb) } != 0;
    if ok && perf.SystemCache > 0 {
        return Some((perf.SystemCache * perf.PageSize) as u64);
    }

    let mut info = ntdll::SystemFileCacheInformation::default();
    let mut ret_len: u32 = 0;
    // SAFETY: the buffer matches the documented layout of the info class.
    let status: NtStatus = unsafe {
        ntdll::NtQuerySystemInformation(
            ntdll::SYSTEM_FILECACHE_INFORMATION,
            &mut info as *mut _ as *mut std::ffi::c_void,
            std::mem::size_of::<ntdll::SystemFileCacheInformation>() as u32,
            &mut ret_len,
        )
    };
    (status == STATUS_SUCCESS).then_some(info.current_size as u64)
}

fn memory_lists(page_size: u64) -> Option<MemoryLists> {
    let mut info = ntdll::SystemMemoryListInformation::default();
    let mut ret_len: u32 = 0;
    // SAFETY: the buffer matches the layout returned by the info class; on
    // failure we simply report "unavailable" to the caller.
    let status: NtStatus = unsafe {
        ntdll::NtQuerySystemInformation(
            ntdll::SYSTEM_MEMORY_LIST_INFORMATION,
            &mut info as *mut _ as *mut std::ffi::c_void,
            std::mem::size_of::<ntdll::SystemMemoryListInformation>() as u32,
            &mut ret_len,
        )
    };
    if status != STATUS_SUCCESS {
        return None;
    }
    let to_bytes = |pages: usize| pages as u64 * page_size;
    let standby_all: usize = info.page_count_by_priority.iter().sum();
    Some(MemoryLists {
        zeroed: to_bytes(info.zero_page_count),
        free: to_bytes(info.free_page_count),
        modified: to_bytes(info.modified_page_count),
        modified_no_write: to_bytes(info.modified_no_write_page_count),
        standby: to_bytes(standby_all),
        standby_low_priority: to_bytes(info.page_count_by_priority[0]),
    })
}

/// Snapshot of physical memory, page file, system cache and page lists.
pub fn query() -> MemoryInfo {
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: dwLength is set as the API requires.
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) } != 0;
    if !ok {
        return MemoryInfo::default();
    }

    let physical = MemoryRegion::new(status.ullTotalPhys, status.ullAvailPhys);
    let pagefile = MemoryRegion::new(status.ullTotalPageFile, status.ullAvailPageFile);
    let system_cache = match system_cache_size() {
        Some(size) => MemoryRegion::new(status.ullTotalPhys, status.ullTotalPhys.saturating_sub(size)),
        None => MemoryRegion::default(),
    };
    let lists = memory_lists(page_size());

    MemoryInfo {
        physical,
        pagefile,
        system_cache,
        lists,
    }
}

/// Used physical memory in bytes; the figure Mem Reduct reports as "freed".
pub fn physical_used() -> u64 {
    query().physical.used
}
