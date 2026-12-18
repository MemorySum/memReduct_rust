//! Typed view over the INI file. Key names match the original Mem Reduct so
//! an existing configuration can be dropped in unchanged.

use crate::config::Config;
use crate::update::{PROXY_PRESETS, UpdateChannel, UpdateRoute};

pub const DEFAULT_AUTOREDUCT_VALUE: u32 = 90;
pub const DEFAULT_AUTOREDUCT_INTERVAL: u32 = 30;
pub const DEFAULT_WARNING_LEVEL: u32 = 70;
pub const DEFAULT_DANGER_LEVEL: u32 = 90;
/// Minimum pause (seconds) between usage-triggered automatic cleanups.
pub const AUTOREDUCT_COOLDOWN: i64 = 30;

/// Default hotkey: Ctrl+F1, encoded as the original does with
/// `MAKEWORD(VK_F1, HOTKEYF_CONTROL)` - the low byte is VK_F1 (0x70) and
/// the high byte holds HOTKEYF_CONTROL (2).
pub const DEFAULT_HOTKEY_CLEAN: u32 = 0x0270;

/// What the first releases stored as the default. It asks for Ctrl+';', a key
/// the capture dialog cannot produce, so a configuration that still carries
/// it never came from the user and is read as "not set".
pub const LEGACY_HOTKEY_CLEAN: u32 = 0x023B;

// Tray colours are COLORREF (0x00BBGGRR), as in the original.
pub const TRAY_COLOR_TEXT: u32 = 0x00FF_FFFF;
pub const TRAY_COLOR_BG: u32 = 0x0000_8040;
pub const TRAY_COLOR_WARNING: u32 = 0x00FF_8040;
pub const TRAY_COLOR_DANGER: u32 = 0x00EC_1C24;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    // General
    pub language: String,
    pub always_on_top: bool,
    pub load_on_startup: bool,
    pub start_minimized: bool,
    pub show_reduct_confirmation: bool,
    pub skip_uac_warning: bool,
    pub check_updates: bool,
    pub use_dark_theme: bool,
    pub show_graph: bool,
    pub show_memory_lists: bool,
    pub ui_scale: f32,

    // Memory cleaning
    pub reduct_mask: u32,
    pub autoreduct_enable: bool,
    pub autoreduct_value: u32,
    pub autoreduct_interval_enable: bool,
    pub autoreduct_interval_value: u32,
    pub allow_standby_list_cleanup: bool,

    // Hotkeys
    pub hotkey_clean_enable: bool,
    pub hotkey_clean: u32,

    // Tray icon
    pub tray_use_transparency: bool,
    pub tray_show_border: bool,
    pub tray_round_corners: bool,
    pub tray_change_bg: bool,
    pub tray_use_antialiasing: bool,
    pub tray_color_text: u32,
    pub tray_color_bg: u32,
    pub tray_color_warning: u32,
    pub tray_color_danger: u32,
    pub tray_level_warning: u32,
    pub tray_level_danger: u32,
    pub tray_action_dc: i32,
    pub tray_action_mc: i32,
    pub tray_font_face: String,
    pub tray_font_size: i32,
    pub tray_font_weight: i32,

    // Notifications / logging
    pub balloon_clean_results: bool,
    pub notifications_sound: bool,
    pub log_clean_results: bool,

    // Statistics / misc
    pub statistic_last_reduct: i64,
    pub update_channel: UpdateChannel,
    pub update_route: UpdateRoute,
    pub update_proxy: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "English".to_string(),
            always_on_top: false,
            load_on_startup: false,
            start_minimized: false,
            show_reduct_confirmation: true,
            skip_uac_warning: false,
            check_updates: false,
            use_dark_theme: true,
            show_graph: true,
            show_memory_lists: true,
            ui_scale: 1.0,

            reduct_mask: crate::native::MASK_DEFAULT,
            autoreduct_enable: false,
            autoreduct_value: DEFAULT_AUTOREDUCT_VALUE,
            autoreduct_interval_enable: false,
            autoreduct_interval_value: DEFAULT_AUTOREDUCT_INTERVAL,
            allow_standby_list_cleanup: false,

            hotkey_clean_enable: false,
            hotkey_clean: DEFAULT_HOTKEY_CLEAN,

            tray_use_transparency: false,
            tray_show_border: false,
            tray_round_corners: false,
            tray_change_bg: true,
            tray_use_antialiasing: false,
            tray_color_text: TRAY_COLOR_TEXT,
            tray_color_bg: TRAY_COLOR_BG,
            tray_color_warning: TRAY_COLOR_WARNING,
            tray_color_danger: TRAY_COLOR_DANGER,
            tray_level_warning: DEFAULT_WARNING_LEVEL,
            tray_level_danger: DEFAULT_DANGER_LEVEL,
            tray_action_dc: 0,
            tray_action_mc: 1,
            tray_font_face: "Lucida Console".to_string(),
            tray_font_size: 8,
            tray_font_weight: 400,

            balloon_clean_results: true,
            notifications_sound: true,
            log_clean_results: false,

            statistic_last_reduct: 0,
            update_channel: UpdateChannel::default(),
            update_route: UpdateRoute::default(),
            update_proxy: PROXY_PRESETS[0].to_string(),
        }
    }
}

fn clamp(value: u32, min: u32, max: u32) -> u32 {
    value.clamp(min, max)
}

impl Settings {
    pub fn load(config: &Config) -> Self {
        let d = Self::default();
        Self {
            language: config.get_string("Language", &d.language),
            always_on_top: config.get_bool("AlwaysOnTop", d.always_on_top),
            load_on_startup: config.get_bool("LoadOnStartup", d.load_on_startup),
            start_minimized: config.get_bool("IsStartMinimized", d.start_minimized),
            show_reduct_confirmation: config
                .get_bool("IsShowReductConfirmation", d.show_reduct_confirmation),
            skip_uac_warning: config.get_bool("IsSkipUacWarning", d.skip_uac_warning),
            check_updates: config.get_bool("IsCheckUpdates", d.check_updates),
            use_dark_theme: config.get_bool("UseDarkTheme", d.use_dark_theme),
            show_graph: config.get_bool("ShowGraph", d.show_graph),
            show_memory_lists: config.get_bool("ShowMemoryLists", d.show_memory_lists),
            ui_scale: clamp_f32(config.get_f32("UiScale", d.ui_scale), 0.75, 2.0),

            reduct_mask: config.get_u32("ReductMask2", d.reduct_mask) & crate::native::MASK_ALL,
            autoreduct_enable: config.get_bool("AutoreductEnable", d.autoreduct_enable),
            autoreduct_value: clamp(
                config.get_u32("AutoreductValue", d.autoreduct_value),
                0,
                100,
            ),
            autoreduct_interval_enable: config
                .get_bool("AutoreductIntervalEnable", d.autoreduct_interval_enable),
            autoreduct_interval_value: clamp(
                config.get_u32("AutoreductIntervalValue", d.autoreduct_interval_value),
                1,
                1440,
            ),
            allow_standby_list_cleanup: config
                .get_bool("IsAllowStandbyListCleanup", d.allow_standby_list_cleanup),

            hotkey_clean_enable: config.get_bool("HotkeyCleanEnable", d.hotkey_clean_enable),
            hotkey_clean: match config.get_u32("HotkeyClean", d.hotkey_clean) {
                LEGACY_HOTKEY_CLEAN => d.hotkey_clean,
                stored => stored,
            },

            tray_use_transparency: config
                .get_bool("TrayUseTransparency", d.tray_use_transparency),
            tray_show_border: config.get_bool("TrayShowBorder", d.tray_show_border),
            tray_round_corners: config.get_bool("TrayRoundCorners", d.tray_round_corners),
            tray_change_bg: config.get_bool("TrayChangeBg", d.tray_change_bg),
            tray_use_antialiasing: config
                .get_bool("TrayUseAntialiasing", d.tray_use_antialiasing),
            tray_color_text: config.get_u32("TrayColorText", d.tray_color_text),
            tray_color_bg: config.get_u32("TrayColorBg", d.tray_color_bg),
            tray_color_warning: config.get_u32("TrayColorWarning", d.tray_color_warning),
            tray_color_danger: config.get_u32("TrayColorDanger", d.tray_color_danger),
            tray_level_warning: clamp(
                config.get_u32("TrayLevelWarning", d.tray_level_warning),
                0,
                100,
            ),
            tray_level_danger: clamp(
                config.get_u32("TrayLevelDanger", d.tray_level_danger),
                0,
                100,
            ),
            tray_action_dc: config.get_i32("TrayActionDc", d.tray_action_dc).clamp(0, 2),
            tray_action_mc: config.get_i32("TrayActionMc", d.tray_action_mc).clamp(0, 2),
            tray_font_face: config.get_string("TrayFontFace", &d.tray_font_face),
            tray_font_size: clamp_i32(config.get_i32("TrayFontSize", d.tray_font_size), 6, 16),
            tray_font_weight: clamp_i32(config.get_i32("TrayFontWeight", d.tray_font_weight), 100, 900),

            balloon_clean_results: config.get_bool("BalloonCleanResults", d.balloon_clean_results),
            notifications_sound: config.get_bool("IsNotificationsSound", d.notifications_sound),
            log_clean_results: config.get_bool("LogCleanResults", d.log_clean_results),

            statistic_last_reduct: config.get_i64("StatisticLastReduct", d.statistic_last_reduct),
            update_channel: UpdateChannel::from_u8(
                config.get_u32("UpdateChannel", d.update_channel.as_u8() as u32) as u8,
            ),
            update_route: UpdateRoute::from_u8(
                config.get_u32("UpdateRoute", d.update_route.as_u8() as u32) as u8,
            ),
            update_proxy: config.get_string("UpdateProxy", &d.update_proxy),
        }
    }

    pub fn save(&self, config: &mut Config) {
        config.set("Language", &self.language);
        config.set("AlwaysOnTop", self.always_on_top as u8);
        config.set("LoadOnStartup", self.load_on_startup as u8);
        config.set("IsStartMinimized", self.start_minimized as u8);
        config.set("IsShowReductConfirmation", self.show_reduct_confirmation as u8);
        config.set("IsSkipUacWarning", self.skip_uac_warning as u8);
        config.set("IsCheckUpdates", self.check_updates as u8);
        config.set("UseDarkTheme", self.use_dark_theme as u8);
        config.set("ShowGraph", self.show_graph as u8);
        config.set("ShowMemoryLists", self.show_memory_lists as u8);
        config.set("UiScale", format!("{:.2}", self.ui_scale));

        config.set("ReductMask2", self.reduct_mask);
        config.set("AutoreductEnable", self.autoreduct_enable as u8);
        config.set("AutoreductValue", self.autoreduct_value);
        config.set("AutoreductIntervalEnable", self.autoreduct_interval_enable as u8);
        config.set("AutoreductIntervalValue", self.autoreduct_interval_value);
        config.set("IsAllowStandbyListCleanup", self.allow_standby_list_cleanup as u8);

        config.set("HotkeyCleanEnable", self.hotkey_clean_enable as u8);
        config.set("HotkeyClean", self.hotkey_clean);

        config.set("TrayUseTransparency", self.tray_use_transparency as u8);
        config.set("TrayShowBorder", self.tray_show_border as u8);
        config.set("TrayRoundCorners", self.tray_round_corners as u8);
        config.set("TrayChangeBg", self.tray_change_bg as u8);
        config.set("TrayUseAntialiasing", self.tray_use_antialiasing as u8);
        config.set("TrayColorText", self.tray_color_text);
        config.set("TrayColorBg", self.tray_color_bg);
        config.set("TrayColorWarning", self.tray_color_warning);
        config.set("TrayColorDanger", self.tray_color_danger);
        config.set("TrayLevelWarning", self.tray_level_warning);
        config.set("TrayLevelDanger", self.tray_level_danger);
        config.set("TrayActionDc", self.tray_action_dc);
        config.set("TrayActionMc", self.tray_action_mc);
        config.set("TrayFontFace", &self.tray_font_face);
        config.set("TrayFontSize", self.tray_font_size);
        config.set("TrayFontWeight", self.tray_font_weight);

        config.set("BalloonCleanResults", self.balloon_clean_results as u8);
        config.set("IsNotificationsSound", self.notifications_sound as u8);
        config.set("LogCleanResults", self.log_clean_results as u8);

        config.set("StatisticLastReduct", self.statistic_last_reduct);
        config.set("UpdateChannel", self.update_channel.as_u8());
        config.set("UpdateRoute", self.update_route.as_u8());
        config.set("UpdateProxy", &self.update_proxy);
    }
}

fn clamp_f32(value: f32, min: f32, max: f32) -> f32 {
    if value.is_nan() {
        min
    } else {
        value.clamp(min, max)
    }
}

fn clamp_i32(value: i32, min: i32, max: i32) -> i32 {
    value.clamp(min, max)
}

/// COLORREF (0x00BBGGRR) -> (r, g, b).
pub fn colorref_to_rgb(color: u32) -> (u8, u8, u8) {
    (
        (color & 0xFF) as u8,
        ((color >> 8) & 0xFF) as u8,
        ((color >> 16) & 0xFF) as u8,
    )
}

pub fn rgb_to_colorref(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::cleaner;
    use std::path::PathBuf;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "memreduct-settings-{}-{name}.ini",
            std::process::id()
        ))
    }

    fn write(name: &str, text: &str) -> Config {
        let path = temp_path(name);
        std::fs::write(&path, text).expect("the test file is written");
        Config::load_from(path, false)
    }

    #[test]
    fn a_fresh_installation_gets_the_documented_defaults() {
        let settings = Settings::default();
        assert_eq!(settings.language, "English");
        assert!(settings.show_reduct_confirmation);
        assert!(settings.use_dark_theme);
        assert!(settings.show_graph);
        assert!(settings.show_memory_lists);
        assert!(!settings.autoreduct_enable);
        assert!(!settings.autoreduct_interval_enable);
        assert!(!settings.allow_standby_list_cleanup);
        assert!(!settings.hotkey_clean_enable);
        assert!(!settings.log_clean_results);
        assert_eq!(settings.ui_scale, 1.0);
        assert_eq!(settings.reduct_mask, cleaner::MASK_DEFAULT);
        assert_eq!(settings.autoreduct_value, DEFAULT_AUTOREDUCT_VALUE);
        assert_eq!(settings.autoreduct_interval_value, DEFAULT_AUTOREDUCT_INTERVAL);
        assert_eq!(settings.tray_level_warning, DEFAULT_WARNING_LEVEL);
        assert_eq!(settings.tray_level_danger, DEFAULT_DANGER_LEVEL);
        assert_eq!(settings.tray_action_dc, 0);
        assert_eq!(settings.tray_action_mc, 1);
        assert_eq!(settings.update_channel, UpdateChannel::Stable);
        assert_eq!(settings.update_route, UpdateRoute::Auto);
        assert_eq!(settings.update_proxy, PROXY_PRESETS[0]);
    }

    #[test]
    fn the_old_default_hotkey_is_replaced_on_load() {
        let path = temp_path("legacy-hotkey");
        std::fs::write(
            &path,
            format!("[memreduct]\r\nHotkeyClean={LEGACY_HOTKEY_CLEAN}\r\n"),
        )
        .expect("the test file is written");
        let settings = Settings::load(&Config::load_from(path.clone(), false));
        assert_eq!(settings.hotkey_clean, DEFAULT_HOTKEY_CLEAN);

        // A combination the user really chose has to survive.
        std::fs::write(&path, "[memreduct]\r\nHotkeyClean=624\r\n")
            .expect("the test file is written");
        let settings = Settings::load(&Config::load_from(path.clone(), false));
        assert_eq!(settings.hotkey_clean, 624);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_default_hotkey_is_ctrl_f1() {
        let settings = Settings::default();
        assert_eq!(
            settings.hotkey_clean,
            crate::hotkey::encode_hotkey(false, true, false, 0x70),
            "the default has to be Ctrl+F1"
        );
        assert_eq!(
            crate::hotkey::format_hotkey(settings.hotkey_clean),
            "Ctrl+F1"
        );
    }

    #[test]
    fn an_empty_file_reads_as_the_defaults() {
        let config = write("empty", "[memreduct]\r\n");
        assert_eq!(Settings::load(&config), Settings::default());
        let _ = std::fs::remove_file(config.path);
    }

    #[test]
    fn every_setting_survives_a_save_and_a_load() {
        let path = temp_path("round-trip");
        let mut config = Config::load_from(path.clone(), false);

        let mut settings = Settings::default();
        settings.language = "简体中文".to_string();
        settings.always_on_top = true;
        settings.load_on_startup = true;
        settings.start_minimized = true;
        settings.show_reduct_confirmation = false;
        settings.skip_uac_warning = true;
        settings.check_updates = true;
        settings.use_dark_theme = false;
        settings.show_graph = false;
        settings.show_memory_lists = false;
        settings.ui_scale = 1.25;
        settings.reduct_mask = 0x2A;
        settings.autoreduct_enable = true;
        settings.autoreduct_value = 77;
        settings.autoreduct_interval_enable = true;
        settings.autoreduct_interval_value = 45;
        settings.allow_standby_list_cleanup = true;
        settings.hotkey_clean_enable = true;
        settings.hotkey_clean = 0x0341;
        settings.tray_use_transparency = true;
        settings.tray_show_border = true;
        settings.tray_round_corners = true;
        settings.tray_change_bg = false;
        settings.tray_use_antialiasing = true;
        settings.tray_color_text = 0x0011_2233;
        settings.tray_color_bg = 0x0044_5566;
        settings.tray_color_warning = 0x0077_8899;
        settings.tray_color_danger = 0x00AA_BBCC;
        settings.tray_level_warning = 55;
        settings.tray_level_danger = 88;
        settings.tray_action_dc = 1;
        settings.tray_action_mc = 2;
        settings.tray_font_face = "Consolas".to_string();
        settings.tray_font_size = 12;
        settings.tray_font_weight = 700;
        settings.balloon_clean_results = false;
        settings.notifications_sound = false;
        settings.log_clean_results = true;
        settings.statistic_last_reduct = 1_700_000_000;
        settings.update_channel = UpdateChannel::Beta;
        settings.update_route = UpdateRoute::Proxy;
        settings.update_proxy = PROXY_PRESETS[2].to_string();

        settings.save(&mut config);
        config.save().expect("the configuration is written");

        let reloaded = Settings::load(&Config::load_from(path.clone(), false));
        assert_eq!(reloaded, settings);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn values_outside_their_range_are_clamped() {
        let config = write(
            "clamped",
            "[memreduct]\r\nAutoreductValue=500\r\nAutoreductIntervalValue=0\r\n\
             UiScale=9.5\r\nTrayFontSize=1\r\nTrayFontWeight=5\r\n\
             TrayActionDc=9\r\nTrayActionMc=-4\r\nTrayLevelWarning=200\r\n\
             TrayLevelDanger=250\r\nAutoreductIntervalValue=99999\r\n",
        );
        let settings = Settings::load(&config);
        assert_eq!(settings.autoreduct_value, 100);
        assert_eq!(settings.autoreduct_interval_value, 1440);
        assert_eq!(settings.ui_scale, 2.0);
        assert_eq!(settings.tray_font_size, 6);
        assert_eq!(settings.tray_font_weight, 100);
        assert_eq!(settings.tray_action_dc, 2);
        assert_eq!(settings.tray_action_mc, 0);
        assert_eq!(settings.tray_level_warning, 100);
        assert_eq!(settings.tray_level_danger, 100);
        let _ = std::fs::remove_file(config.path);
    }

    #[test]
    fn a_broken_scale_falls_back_to_a_usable_value() {
        let path = temp_path("scale");
        for (text, expected) in [
            ("[memreduct]\r\nUiScale=NaN\r\n", 0.75),
            ("[memreduct]\r\nUiScale=not a number\r\n", 1.0),
            ("[memreduct]\r\nUiScale=0.1\r\n", 0.75),
            ("[memreduct]\r\nUiScale=1.75\r\n", 1.75),
        ] {
            std::fs::write(&path, text).expect("the test file is written");
            let settings = Settings::load(&Config::load_from(path.clone(), false));
            assert_eq!(settings.ui_scale, expected, "for {text:?}");
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_cleaning_mask_never_leaves_the_known_regions() {
        let config = write("mask", "[memreduct]\r\nReductMask2=4095\r\n");
        assert_eq!(Settings::load(&config).reduct_mask, cleaner::MASK_ALL);
        let _ = std::fs::remove_file(config.path);
    }

    #[test]
    fn colours_round_trip_through_colorref() {
        assert_eq!(rgb_to_colorref(0x11, 0x22, 0x33), 0x0033_2211);
        assert_eq!(colorref_to_rgb(0x0033_2211), (0x11, 0x22, 0x33));
        for (r, g, b) in [(0u8, 0, 0), (255, 255, 255), (0x12, 0x34, 0x56), (1, 2, 3)] {
            assert_eq!(colorref_to_rgb(rgb_to_colorref(r, g, b)), (r, g, b));
        }
        for color in [
            TRAY_COLOR_TEXT,
            TRAY_COLOR_BG,
            TRAY_COLOR_WARNING,
            TRAY_COLOR_DANGER,
        ] {
            let (r, g, b) = colorref_to_rgb(color);
            assert_eq!(rgb_to_colorref(r, g, b), color);
        }
    }

    #[test]
    fn the_update_channel_and_route_round_trip() {
        for channel in [UpdateChannel::Stable, UpdateChannel::Beta] {
            assert_eq!(UpdateChannel::from_u8(channel.as_u8()), channel);
        }
        for route in [UpdateRoute::Auto, UpdateRoute::Direct, UpdateRoute::Proxy] {
            assert_eq!(UpdateRoute::from_u8(route.as_u8()), route);
        }
        assert_eq!(UpdateChannel::from_u8(9), UpdateChannel::Stable);
        assert_eq!(UpdateRoute::from_u8(9), UpdateRoute::Auto);
    }
}
