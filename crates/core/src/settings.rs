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
/// `MAKEWORD(VK_F1, HOTKEYF_CONTROL)`.
pub const DEFAULT_HOTKEY_CLEAN: u32 = 0x023B;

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
            hotkey_clean: config.get_u32("HotkeyClean", d.hotkey_clean),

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
