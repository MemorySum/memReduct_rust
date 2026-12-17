use super::memory;
use super::ntdll::{self, NtStatus};
use super::privilege;
use super::volume;

// Memory cleaning mask, bit-compatible with the original Mem Reduct so an
// existing memreduct.ini keeps working.
pub const WORKING_SET: u32 = 0x01;
pub const SYSTEM_FILE_CACHE: u32 = 0x02;
pub const STANDBY_PRIORITY0_LIST: u32 = 0x04;
pub const STANDBY_LIST: u32 = 0x08;
pub const MODIFIED_LIST: u32 = 0x10;
pub const COMBINE_MEMORY_LISTS: u32 = 0x20;
pub const REGISTRY_CACHE: u32 = 0x40;
pub const MODIFIED_FILE_CACHE: u32 = 0x80;

pub const MASK_ALL: u32 = 0xFF;
pub const MASK_DEFAULT: u32 = WORKING_SET
    | SYSTEM_FILE_CACHE
    | STANDBY_PRIORITY0_LIST
    | REGISTRY_CACHE
    | COMBINE_MEMORY_LISTS
    | MODIFIED_FILE_CACHE;
/// Regions that can stall the machine for a while (hence excluded from
/// automatic cleaning unless the user opts in).
pub const MASK_FREEZES: u32 = STANDBY_LIST | MODIFIED_LIST;

/// Every region in mask order, for menus and CLI output.
pub const REGIONS: [(u32, &str); 8] = [
    (WORKING_SET, "working-set"),
    (SYSTEM_FILE_CACHE, "system-file-cache"),
    (MODIFIED_FILE_CACHE, "modified-file-cache"),
    (MODIFIED_LIST, "modified-page-list"),
    (STANDBY_LIST, "standby-list"),
    (STANDBY_PRIORITY0_LIST, "standby-list-priority0"),
    (REGISTRY_CACHE, "registry-cache"),
    (COMBINE_MEMORY_LISTS, "combine-memory-lists"),
];

pub const STATUS_PRIVILEGE_NOT_HELD: NtStatus = 0xC000_0061u32 as i32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanSource {
    Auto,
    Manual,
    Hotkey,
    CommandLine,
}

impl CleanSource {
    pub fn label(self) -> &'static str {
        match self {
            CleanSource::Auto => "Cleanup (Auto)",
            CleanSource::Manual => "Cleanup (Manual)",
            CleanSource::Hotkey => "Cleanup (Hotkey)",
            CleanSource::CommandLine => "Cleanup (Command-line)",
        }
    }
}

/// Result of one cleaning region.
#[derive(Clone, Debug)]
pub struct StepResult {
    pub region: u32,
    pub status: Result<(), String>,
}

#[derive(Clone, Debug)]
pub struct CleanOutcome {
    pub mask: u32,
    pub before: u64,
    pub after: u64,
    pub freed: u64,
    pub steps: Vec<StepResult>,
}

impl CleanOutcome {
    pub fn failures(&self) -> Vec<&StepResult> {
        self.steps.iter().filter(|s| s.status.is_err()).collect()
    }
}

fn set_memory_list_command(command: u32) -> Result<(), String> {
    let mut command = command;
    // SAFETY: the kernel reads a single SYSTEM_MEMORY_LIST_COMMAND (ULONG).
    let status = unsafe {
        ntdll::NtSetSystemInformation(
            ntdll::SYSTEM_MEMORY_LIST_INFORMATION,
            &mut command as *mut u32 as *mut std::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        )
    };
    if status == ntdll::STATUS_SUCCESS {
        Ok(())
    } else {
        Err(ntdll::nt_status_message(status))
    }
}

fn trim_system_file_cache() -> Result<(), String> {
    // The kernel trims the system file cache when the working set limits of
    // the cache are lowered; SIZE_T::MAX means "no limit", which is how the
    // original Mem Reduct asks for a trim.
    let mut info = ntdll::SystemFileCacheInformation {
        current_size: 0,
        peak_size: 0,
        page_fault_count: 0,
        minimum_working_set: usize::MAX,
        maximum_working_set: usize::MAX,
    };
    // SAFETY: the struct matches the layout the info class expects.
    let status = unsafe {
        ntdll::NtSetSystemInformation(
            ntdll::SYSTEM_FILECACHE_INFORMATION_EX,
            &mut info as *mut _ as *mut std::ffi::c_void,
            std::mem::size_of::<ntdll::SystemFileCacheInformation>() as u32,
        )
    };
    if status == ntdll::STATUS_SUCCESS {
        Ok(())
    } else {
        Err(ntdll::nt_status_message(status))
    }
}

fn flush_registry_cache() -> Result<(), String> {
    // SAFETY: this info class takes no payload.
    let status = unsafe {
        ntdll::NtSetSystemInformation(
            ntdll::SYSTEM_REGISTRY_RECONCILIATION_INFORMATION,
            std::ptr::null_mut(),
            0,
        )
    };
    if status == ntdll::STATUS_SUCCESS {
        Ok(())
    } else {
        Err(ntdll::nt_status_message(status))
    }
}

fn combine_memory_lists() -> Result<(), String> {
    let mut info = ntdll::MemoryCombineInformationEx::default();
    // SAFETY: zeroed structure of the documented size for this info class.
    let status = unsafe {
        ntdll::NtSetSystemInformation(
            ntdll::SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION,
            &mut info as *mut _ as *mut std::ffi::c_void,
            std::mem::size_of::<ntdll::MemoryCombineInformationEx>() as u32,
        )
    };
    if status == ntdll::STATUS_SUCCESS {
        Ok(())
    } else {
        Err(ntdll::nt_status_message(status))
    }
}

/// Run every cleaning region in `mask` and report how much memory was freed.
///
/// The caller is responsible for deciding what to do when the process is not
/// elevated; without an administrator token every region fails with
/// "privilege not held".
pub fn clean(mask: u32) -> CleanOutcome {
    let before = memory::physical_used();
    let mut steps = Vec::new();

    if !privilege::is_elevated() {
        for (region, _) in REGIONS {
            if mask & region != 0 {
                steps.push(StepResult {
                    region,
                    status: Err(ntdll::nt_status_message(STATUS_PRIVILEGE_NOT_HELD)),
                });
            }
        }
        return CleanOutcome {
            mask,
            before,
            after: before,
            freed: 0,
            steps,
        };
    }

    privilege::enable_privileges();
    let (major, minor, _) = ntdll::os_version();

    let mut push = |region: u32, result: Result<(), String>| {
        steps.push(StepResult { region, status: result });
    };

    if mask & WORKING_SET != 0 {
        push(
            WORKING_SET,
            set_memory_list_command(ntdll::MEMORY_EMPTY_WORKING_SETS),
        );
    }
    if mask & SYSTEM_FILE_CACHE != 0 {
        push(SYSTEM_FILE_CACHE, trim_system_file_cache());
    }
    if mask & MODIFIED_FILE_CACHE != 0 {
        push(
            MODIFIED_FILE_CACHE,
            volume::flush_volume_cache().map(|_| ()),
        );
    }
    if mask & MODIFIED_LIST != 0 {
        push(
            MODIFIED_LIST,
            set_memory_list_command(ntdll::MEMORY_FLUSH_MODIFIED_LIST),
        );
    }
    if mask & STANDBY_LIST != 0 {
        push(
            STANDBY_LIST,
            set_memory_list_command(ntdll::MEMORY_PURGE_STANDBY_LIST),
        );
    }
    if mask & STANDBY_PRIORITY0_LIST != 0 {
        push(
            STANDBY_PRIORITY0_LIST,
            set_memory_list_command(ntdll::MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST),
        );
    }
    if mask & REGISTRY_CACHE != 0 && (major, minor) >= (6, 3) {
        push(REGISTRY_CACHE, flush_registry_cache());
    }
    if mask & COMBINE_MEMORY_LISTS != 0 && major >= 10 {
        push(COMBINE_MEMORY_LISTS, combine_memory_lists());
    }

    let after = memory::physical_used();
    CleanOutcome {
        mask,
        before,
        after,
        freed: before.saturating_sub(after),
        steps,
    }
}
