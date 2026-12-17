//! Windows native layer: undocumented NT calls used for memory cleaning,
//! documented Win32 calls for everything else.

pub mod cleaner;
pub mod memory;
pub mod ntdll;
pub mod privilege;
pub mod tweaks;
pub mod volume;

pub use cleaner::{clean, CleanOutcome, CleanSource, StepResult, MASK_ALL, MASK_DEFAULT};
pub use memory::{query, MemoryInfo, MemoryLists, MemoryRegion};
pub use ntdll::{nt_status_message, os_version, NtStatus};
pub use privilege::{enable_privileges, is_elevated, relaunch_as_admin};
