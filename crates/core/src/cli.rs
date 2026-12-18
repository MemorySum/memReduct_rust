//! Command-line interface shared by `memreduct-cli.exe` and by
//! `memreduct.exe -clean[:full]`.

use crate::config::Config;
use crate::i18n::{self, Lang};
use crate::native::{self, cleaner};
use crate::settings::Settings;
use crate::util::format_bytes;
use clap::{Parser, Subcommand};
use windows_sys::Win32::System::Console::SetConsoleOutputCP;

#[derive(Parser, Debug)]
#[command(
    name = "memreduct",
    version,
    about = "Mem Reduct - monitor and clean system memory",
    disable_help_subcommand = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Clean memory regions
    Clean {
        /// Clean every region (same as the original -clean:full)
        #[arg(long)]
        full: bool,
        /// Explicit region mask (bitwise OR of region bits)
        #[arg(long, value_name = "MASK")]
        mask: Option<u32>,
    },
    /// Show current memory usage
    Status,
    /// List memory regions and the default cleaning mask
    Regions,
    /// Print the configuration file path
    ConfigPath,
    /// Show the memory management registry tweaks
    Tweaks,
}

/// Translate the original `-clean` / `-clean:full` switches into subcommands.
///
/// `-clean:full` asks for every region, so it becomes `clean --full`; plain
/// `-clean` keeps the configured mask.
pub fn normalize_legacy_args(args: Vec<String>) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len() + 1);
    for arg in args {
        match arg.as_str() {
            "-clean" => out.push("clean".to_string()),
            "-clean:full" => {
                out.push("clean".to_string());
                out.push("--full".to_string());
            }
            other => out.push(other.to_string()),
        }
    }
    out
}

/// Does the argument list ask for command-line work rather than the GUI?
pub fn wants_cli(args: &[String]) -> bool {
    args.iter()
        .skip(1)
        .any(|a| a == "-clean" || a == "-clean:full" || a == "--help" || a == "-h" || a == "--version" || a == "-V")
}

pub fn run(args: Vec<String>) -> i32 {
    // SAFETY: setting the console code page has no preconditions.
    unsafe {
        SetConsoleOutputCP(65001);
    }

    let cli = match Cli::try_parse_from(normalize_legacy_args(args)) {
        Ok(cli) => cli,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() { 2 } else { 0 };
        }
    };

    let config = Config::load();
    let settings = Settings::load(&config);
    let lang = Lang::load(&settings.language);

    match cli.command {
        Command::Clean { full, mask } => cmd_clean(&config, &settings, &lang, full, mask),
        Command::Status => {
            print_status(&lang);
            0
        }
        Command::Regions => {
            print_regions(&settings);
            0
        }
        Command::ConfigPath => {
            println!("{}", config.path.display());
            if config.portable {
                println!("({})", lang.t("IDS_PORTABLE_MODE"));
            }
            0
        }
        Command::Tweaks => {
            for (name, enabled) in native::tweaks::states() {
                println!("{name} = {}", if enabled { 1 } else { 0 });
            }
            0
        }
    }
}

fn cmd_clean(
    config: &Config,
    settings: &Settings,
    lang: &Lang,
    full: bool,
    mask: Option<u32>,
) -> i32 {
    let mask = mask.unwrap_or(if full {
        cleaner::MASK_ALL
    } else {
        settings.reduct_mask
    });

    if !native::is_elevated() {
        eprintln!("{}", lang.t("IDS_STATUS_NOPRIVILEGES"));
        return 2;
    }

    let names: Vec<String> = cleaner::REGIONS
        .iter()
        .filter(|(bit, _)| mask & bit != 0)
        .map(|(bit, _)| lang.t(i18n::region_key(*bit)))
        .collect();
    println!("{}: {}", lang.t("IDS_REGIONS"), names.join(", "));

    let outcome = native::clean(mask);
    let mut failed = 0;
    for step in &outcome.steps {
        let name = lang.t(i18n::region_key(step.region));
        match &step.status {
            Ok(()) => println!("  [ok]   {name}"),
            Err(e) => {
                failed += 1;
                println!("  [fail] {name}: {e}");
            }
        }
    }
    println!(
        "{}: {} ({} {} -> {})",
        lang.t("IDS_FREED"),
        format_bytes(outcome.freed),
        lang.t("IDS_ITEM_1"),
        format_bytes(outcome.before),
        format_bytes(outcome.after)
    );

    // Remember the cleaning time so automatic cleaning keeps its cooldown.
    let mut config = Config::load_from(config.path.clone(), config.portable);
    let mut settings = Settings::load(&config);
    settings.statistic_last_reduct = crate::util::now_unix();
    settings.save(&mut config);
    let _ = config.save();

    if failed == 0 {
        0
    } else {
        1
    }
}

fn print_status(lang: &Lang) {
    let info = native::query();
    let row = |name: String, region: &native::MemoryRegion| {
        println!(
            "{name:<20} {:>3}%   {} / {}   ({}: {})",
            region.percent,
            format_bytes(region.used),
            format_bytes(region.total),
            lang.t("IDS_ITEM_2"),
            format_bytes(region.free)
        );
    };
    row(lang.t("IDS_GROUP_1"), &info.physical);
    row(lang.t("IDS_GROUP_2"), &info.pagefile);
    row(lang.t("IDS_GROUP_3"), &info.system_cache);

    if let Some(lists) = &info.lists {
        println!();
        println!("{}:", lang.t("IDS_MEMORY_LISTS"));
        println!("  {:<22} {}", lang.t("IDS_LIST_ZEROED"), format_bytes(lists.zeroed));
        println!("  {:<22} {}", lang.t("IDS_LIST_FREE"), format_bytes(lists.free));
        println!("  {:<22} {}", lang.t("IDS_LIST_MODIFIED"), format_bytes(lists.modified));
        println!("  {:<22} {}", lang.t("IDS_LIST_STANDBY"), format_bytes(lists.standby));
        println!(
            "  {:<22} {}",
            lang.t("IDS_LIST_STANDBY_LOW"),
            format_bytes(lists.standby_low_priority)
        );
    }
}

fn print_regions(settings: &Settings) {
    for (bit, name) in cleaner::REGIONS {
        println!(
            "0x{:02X}  {name:<24} {}",
            bit,
            if settings.reduct_mask & bit != 0 { "on" } else { "off" }
        );
    }
    println!("default mask: 0x{:02X}", cleaner::MASK_DEFAULT);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn the_legacy_switches_become_the_clean_subcommand() {
        assert_eq!(
            normalize_legacy_args(args(&["memreduct", "-clean"])),
            args(&["memreduct", "clean"])
        );
        assert_eq!(
            normalize_legacy_args(args(&["memreduct", "-clean:full"])),
            args(&["memreduct", "clean", "--full"])
        );
        assert_eq!(
            normalize_legacy_args(args(&["memreduct", "status"])),
            args(&["memreduct", "status"])
        );
    }

    #[test]
    fn only_the_documented_switches_ask_for_the_command_line() {
        for switch in ["-clean", "-clean:full", "--help", "-h", "--version", "-V"] {
            assert!(wants_cli(&args(&["memreduct", switch])), "{switch}");
        }
        assert!(!wants_cli(&args(&["memreduct"])));
        assert!(!wants_cli(&args(&["memreduct", "status"])));
        // The program name itself is never a switch.
        assert!(!wants_cli(&args(&["-clean"])));
    }

    #[test]
    fn the_legacy_full_switch_asks_for_every_region() {
        let normalized = normalize_legacy_args(args(&["memreduct", "-clean:full"]));
        match Cli::try_parse_from(normalized)
            .expect("the legacy switch parses")
            .command
        {
            Command::Clean { full, mask } => {
                assert!(full, "-clean:full has to clean every region");
                assert_eq!(mask, None);
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }

    #[test]
    fn the_legacy_plain_switch_keeps_the_configured_mask() {
        let normalized = normalize_legacy_args(args(&["memreduct", "-clean"]));
        match Cli::try_parse_from(normalized)
            .expect("the legacy switch parses")
            .command
        {
            Command::Clean { full, mask } => {
                assert!(!full);
                assert_eq!(mask, None);
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }

    #[test]
    fn the_subcommands_parse() {
        match Cli::try_parse_from(args(&["memreduct", "clean", "--mask", "3"]))
            .expect("clean parses")
            .command
        {
            Command::Clean { full, mask } => {
                assert!(!full);
                assert_eq!(mask, Some(3));
            }
            other => panic!("unexpected command: {other:?}"),
        }

        for (name, matches) in [
            ("status", matches!(Command::Status, Command::Status)),
            ("regions", matches!(Command::Regions, Command::Regions)),
            ("config-path", matches!(Command::ConfigPath, Command::ConfigPath)),
            ("tweaks", matches!(Command::Tweaks, Command::Tweaks)),
        ] {
            let cli = Cli::try_parse_from(args(&["memreduct", name]))
                .unwrap_or_else(|e| panic!("{name} does not parse: {e}"));
            assert!(matches, "{name} parsed as {:?}", cli.command);
        }
    }

    #[test]
    fn a_wrong_command_line_is_rejected() {
        for bad in [
            args(&["memreduct"]),
            args(&["memreduct", "bogus"]),
            args(&["memreduct", "clean", "--mask", "not a number"]),
        ] {
            let error = Cli::try_parse_from(bad.clone()).expect_err("this must not parse");
            assert!(error.use_stderr(), "{bad:?} should be reported as an error");
        }
    }

    #[test]
    fn help_and_version_are_not_errors() {
        for switch in ["--help", "-h", "--version", "-V"] {
            let error = Cli::try_parse_from(args(&["memreduct", switch]))
                .expect_err("clap answers these itself");
            assert!(!error.use_stderr(), "{switch} should print and exit cleanly");
        }
    }
}
