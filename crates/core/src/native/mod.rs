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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_snapshot_is_plausible() {
        let info = query();
        assert!(
            info.physical.total > 0,
            "the machine reports no physical memory"
        );
        assert_eq!(
            info.physical.used + info.physical.free,
            info.physical.total,
            "used and free have to add up to the total"
        );
        assert!(info.physical.percent <= 100);
        assert!(
            info.pagefile.total > 0,
            "the machine reports no page file"
        );
        assert!(
            info.system_cache.total > 0,
            "the system working set could not be read"
        );
        if let Some(lists) = info.lists {
            assert_eq!(
                lists.standby_low_priority <= lists.standby,
                true,
                "the low priority standby list is part of the standby list"
            );
        }
    }

    #[test]
    fn the_windows_version_is_reported() {
        let (major, minor, build) = os_version();
        assert!(
            major >= 6,
            "unexpected Windows version {major}.{minor}.{build}"
        );
        assert!(build > 0, "no build number was reported");
    }

    #[test]
    fn every_region_is_listed_once_inside_the_full_mask() {
        let mut seen = 0u32;
        for (bit, name) in cleaner::REGIONS {
            assert_eq!(bit.count_ones(), 1, "{name} is not a single bit");
            assert_eq!(seen & bit, 0, "{name} is listed twice");
            seen |= bit;
            assert_eq!(MASK_ALL & bit, bit, "{name} is outside the full mask");
        }
        assert_eq!(seen, MASK_ALL, "the region list misses a bit");
    }

    #[test]
    fn the_default_mask_stays_away_from_the_freezing_regions() {
        assert_eq!(MASK_DEFAULT & MASK_ALL, MASK_DEFAULT);
        assert_eq!(
            cleaner::MASK_FREEZES,
            cleaner::STANDBY_LIST | cleaner::MODIFIED_LIST
        );
        assert_eq!(
            MASK_DEFAULT & cleaner::MASK_FREEZES,
            0,
            "the default must not touch the regions that can stall the machine"
        );
        assert_ne!(MASK_DEFAULT, 0, "the default mask has to clean something");
    }

    #[test]
    fn the_cleaning_sources_are_told_apart() {
        let labels = [
            CleanSource::Auto.label(),
            CleanSource::Manual.label(),
            CleanSource::Hotkey.label(),
            CleanSource::CommandLine.label(),
        ];
        let mut unique = labels.to_vec();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), labels.len(), "labels repeat: {labels:?}");
    }

    #[test]
    fn an_empty_mask_cleans_nothing() {
        let outcome = clean(0);
        assert_eq!(outcome.mask, 0);
        assert!(
            outcome.steps.is_empty(),
            "no region may run for an empty mask"
        );
        assert!(outcome.failures().is_empty());
    }

    #[test]
    fn without_privileges_every_region_reports_the_missing_privilege() {
        if is_elevated() {
            // Running the suite as administrator would really clean memory.
            return;
        }
        let outcome = clean(MASK_ALL);
        assert_eq!(outcome.steps.len(), cleaner::REGIONS.len());
        assert_eq!(outcome.freed, 0);
        for step in &outcome.steps {
            assert!(
                step.status.is_err(),
                "region {:#04x} succeeded without privileges",
                step.region
            );
        }
        assert_eq!(outcome.failures().len(), outcome.steps.len());
    }

    #[test]
    fn failures_are_listed_on_their_own() {
        let outcome = CleanOutcome {
            mask: MASK_ALL,
            before: 100,
            after: 40,
            freed: 60,
            steps: vec![
                StepResult {
                    region: cleaner::WORKING_SET,
                    status: Ok(()),
                },
                StepResult {
                    region: cleaner::STANDBY_LIST,
                    status: Err("nope".to_string()),
                },
            ],
        };
        let failures = outcome.failures();
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].region, cleaner::STANDBY_LIST);
    }

    #[test]
    fn status_codes_read_as_text() {
        assert!(nt_status_message(0).starts_with("success"));
        assert!(nt_status_message(0xC000_0061u32 as i32).contains("privilege not held"));
        assert_eq!(
            nt_status_message(0xC000_1234u32 as i32),
            "NTSTATUS 0xC0001234"
        );
    }
}
