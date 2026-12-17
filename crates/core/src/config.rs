//! INI configuration file, compatible with the original `memreduct.ini`
//! (section `[memreduct]`, same key names and value encodings).

use crate::util;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const SECTION: &str = "memreduct";

pub struct Config {
    pub path: PathBuf,
    /// True when the file lives next to the executable (portable mode).
    pub portable: bool,
    values: BTreeMap<String, String>,
}

fn appdata_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    Path::new(&base)
        .join("Henry++")
        .join("Mem Reduct")
        .join("memreduct.ini")
}

impl Config {
    /// Portable mode: a `memreduct.ini` next to the executable wins over the
    /// per-user copy in %APPDATA%.
    pub fn load() -> Self {
        let portable_path = util::exe_dir().join("memreduct.ini");
        if portable_path.is_file() {
            Self::load_from(portable_path, true)
        } else {
            Self::load_from(appdata_path(), false)
        }
    }

    pub fn load_from(path: PathBuf, portable: bool) -> Self {
        let mut config = Self {
            path,
            portable,
            values: BTreeMap::new(),
        };
        if let Ok(text) = std::fs::read_to_string(&config.path) {
            config.parse(&text);
        }
        config
    }

    fn parse(&mut self, text: &str) {
        let mut in_section = false;
        for raw in text.lines() {
            let line = raw.trim().trim_start_matches('\u{feff}');
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                in_section = line[1..line.len() - 1].eq_ignore_ascii_case(SECTION);
                continue;
            }
            if !in_section {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                self.values
                    .insert(key.trim().to_string(), value.trim().to_string());
            }
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(|s| s.as_str())
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        match self.get(key) {
            Some(v) => matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes"),
            None => default,
        }
    }

    pub fn get_u32(&self, key: &str, default: u32) -> u32 {
        self.get(key).and_then(|v| v.parse().ok()).unwrap_or(default)
    }

    pub fn get_i32(&self, key: &str, default: i32) -> i32 {
        self.get(key).and_then(|v| v.parse().ok()).unwrap_or(default)
    }

    pub fn get_i64(&self, key: &str, default: i64) -> i64 {
        self.get(key).and_then(|v| v.parse().ok()).unwrap_or(default)
    }

    pub fn get_f32(&self, key: &str, default: f32) -> f32 {
        self.get(key).and_then(|v| v.parse().ok()).unwrap_or(default)
    }

    pub fn get_string(&self, key: &str, default: &str) -> String {
        self.get(key).unwrap_or(default).to_string()
    }

    pub fn set(&mut self, key: &str, value: impl ToString) {
        self.values.insert(key.to_string(), value.to_string());
    }

    pub fn clear(&mut self) {
        self.values.clear();
    }

    pub fn save(&self) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut out = String::from(
            "; Mem Reduct configuration\r\n; Compatible with the original memreduct.ini\r\n[memreduct]\r\n",
        );
        for (key, value) in &self.values {
            out.push_str(&format!("{key}={value}\r\n"));
        }
        std::fs::write(&self.path, out)
    }
}
