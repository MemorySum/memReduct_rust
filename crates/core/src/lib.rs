//! Core library for Mem Reduct (Rust rewrite).
//!
//! The GUI binary (`memreduct.exe`) and the console binary (`memreduct-cli.exe`)
//! both sit on top of this crate.

pub mod autostart;
pub mod cli;
pub mod config;
pub mod console;
pub mod hotkey;
pub mod i18n;
pub mod icon;
pub mod logging;
pub mod native;
pub mod settings;
pub mod skipuac;
pub mod tray;
pub mod update;
pub mod util;

pub const APP_NAME: &str = "Mem Reduct";
pub const APP_NAME_SHORT: &str = "memreduct";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_WEBSITE: &str = "https://github.com/henrypp/memreduct";
