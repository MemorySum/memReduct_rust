//! Localization. Built-in English and Simplified Chinese, plus drop-in
//! language files in the original Mem Reduct format (`i18n\<Name>.ini`,
//! one `[<language name>]` section with `IDS_*=value` entries).

use crate::util;
use std::collections::HashMap;
use std::path::Path;

pub const ENGLISH: &str = "English";
pub const CHINESE: &str = "简体中文";

const EN: &[(&str, &str)] = &[
    ("IDS_FILE", "File"),
    ("IDS_SETTINGS", "Settings"),
    ("IDS_EXIT", "Exit"),
    ("IDS_LANGUAGE", "Language"),
    ("IDS_HELP", "Help"),
    ("IDS_WEBSITE", "Website"),
    ("IDS_CHECKUPDATES", "Check for updates"),
    ("IDS_ABOUT", "About"),
    ("IDS_TRAY_SHOW", "Show/Hide"),
    ("IDS_TRAY_DISABLE", "Disable"),
    ("IDS_TRAY_POPUP_1", "Clean areas"),
    ("IDS_TRAY_POPUP_2", "Clean when above"),
    ("IDS_TRAY_POPUP_3", "Clean every"),
    ("IDS_CLEAN", "Clean memory"),
    ("IDS_CLEANING", "Cleaning..."),
    ("IDS_GROUP_1", "Physical memory"),
    ("IDS_GROUP_2", "Pagefile"),
    ("IDS_GROUP_3", "System working set"),
    ("IDS_ITEM_1", "Usage"),
    ("IDS_ITEM_2", "Available"),
    ("IDS_ITEM_3", "Total"),
    ("IDS_SETTINGS_GENERAL", "General"),
    ("IDS_SETTINGS_MEMORY", "Memory cleaning"),
    ("IDS_SETTINGS_APPEARANCE", "Appearance"),
    ("IDS_SETTINGS_TRAY", "Tray icon"),
    ("IDS_TITLE_ADVANCED", "Advanced"),
    ("IDS_OVERVIEW", "Overview"),
    ("IDS_CLOSE", "Close"),
    ("IDS_OK", "OK"),
    ("IDS_CANCEL", "Cancel"),
    ("IDS_YES", "Yes"),
    ("IDS_NO", "No"),
    ("IDS_SHOW", "Show"),
    ("IDS_HIDE", "Hide"),
    ("IDS_TITLE_1", "General configuration"),
    ("IDS_TITLE_2", "Language"),
    ("IDS_TITLE_3", "Memory regions to be cleaned"),
    ("IDS_TITLE_4", "Memory management"),
    ("IDS_TITLE_5", "Hotkeys (global)"),
    ("IDS_TITLE_6", "Style"),
    ("IDS_TITLE_7", "Color indication"),
    ("IDS_TITLE_8", "Mouse control"),
    ("IDS_TITLE_9", "Balloon tips"),
    ("IDS_ALWAYSONTOP_CHK", "Always on top"),
    ("IDS_LOADONSTARTUP_CHK", "Load on system startup"),
    ("IDS_STARTMINIMIZED_CHK", "Start minimized"),
    ("IDS_REDUCTCONFIRMATION_CHK", "Confirm memory cleaning start"),
    ("IDS_SKIPUACWARNING_CHK", "Skip \"User Account Control\" prompt warning"),
    ("IDS_CHECKUPDATES_CHK", "Periodically check for updates (recommended)"),
    ("IDS_LANGUAGE_HINT", "Select language:"),
    ("IDS_AUTOREDUCTENABLE_CHK", "Clean when above: (%)"),
    ("IDS_AUTOREDUCTINTERVALENABLE_CHK", "Clean every: (min.)"),
    ("IDS_HOTKEY_CLEAN_CHK", "Clean memory:"),
    ("IDS_TRAYUSETRANSPARENCY_CHK", "Use transparent background"),
    ("IDS_TRAYSHOWBORDER_CHK", "Show border"),
    ("IDS_TRAYROUNDCORNERS_CHK", "Round corners"),
    ("IDS_TRAYCHANGEBG_CHK", "Change background color (instead text and border)"),
    ("IDS_TRAYUSEANTIALIASING_CHK", "Use antialiasing"),
    ("IDS_FONT_HINT", "Font:"),
    ("IDS_FONT_FACE", "Font face"),
    ("IDS_FONT_SIZE", "Font size"),
    ("IDS_FONT_WEIGHT", "Font weight"),
    ("IDS_COLOR_TEXT_HINT", "Text color"),
    ("IDS_COLOR_BACKGROUND_HINT", "Background color"),
    ("IDS_COLOR_WARNING_HINT", "\"Warning level\" color"),
    ("IDS_COLOR_DANGER_HINT", "\"Danger level\" color"),
    ("IDS_TRAYLEVELWARNING_HINT", "\"Warning level\" started at: (%)"),
    ("IDS_TRAYLEVELDANGER_HINT", "\"Danger level\" started at: (%)"),
    ("IDS_TRAYACTIONSC_HINT", "Single click:"),
    ("IDS_TRAYACTIONMC_HINT", "Middle click:"),
    ("IDS_TRAY_ACTION_1", "Show/Hide"),
    ("IDS_TRAY_ACTION_2", "Clean memory"),
    ("IDS_TRAY_ACTION_3", "Open task manager"),
    ("IDS_SHOW_CLEAN_RESULT_CHK", "Show memory cleaning results"),
    ("IDS_QUESTION", "Are you sure you want to clean the memory?"),
    ("IDS_QUESTION_WARNING", "Switching-on \"Standby list\" and \"Modified page list\" may freeze your computer for almost a minute or so, are you sure to enable this option?"),
    ("IDS_QUESTION_FLAG_CHK", "Do not ask again"),
    ("IDS_STATUS_CLEANED", "Memory was released with %s result."),
    ("IDS_STATUS_NOPRIVILEGES", "Required administrator privileges, please run program as administrator!"),
    ("IDS_RESET", "Reset"),
    ("IDS_QUESTION_RESET", "Are you really sure you want to reset all application settings?"),
    ("IDS_NOTIFICATIONSOUND_CHK", "Enable notifications sound"),
    ("IDS_VIEW", "View"),
    ("IDS_USEDARKTHEME", "Use dark theme"),
    ("IDS_ALLOWSTANDBYLISTCLEANUP_CHK", "Allow \"Standby lists\" and \"Modified page list\" cleanup on autoreduct"),
    ("IDS_LOGRESULTS_CHK", "Log cleaning results into a debug log"),
    ("IDS_MEMREGION_WORKINGSET", "Working set"),
    ("IDS_MEMREGION_SYSTEMFILECACHE", "System file cache"),
    ("IDS_MEMREGION_MODIFIEDFILECACHE", "Modified file cache"),
    ("IDS_MEMREGION_MODIFIEDLIST", "Modified page list"),
    ("IDS_MEMREGION_STANDBYLIST", "Standby list"),
    ("IDS_MEMREGION_STANDBYLISTPRIORITY0", "Standby list (without priority)"),
    ("IDS_MEMREGION_REGISTRYCACHE", "Registry cache"),
    ("IDS_MEMREGION_COMBINEMEMORYLISTS", "Combine memory lists"),
    ("IDS_MEMORY_LISTS", "Memory lists"),
    ("IDS_LIST_ZEROED", "Zeroed"),
    ("IDS_LIST_FREE", "Free"),
    ("IDS_LIST_MODIFIED", "Modified"),
    ("IDS_LIST_STANDBY", "Standby"),
    ("IDS_LIST_STANDBY_LOW", "Standby (priority 0)"),
    ("IDS_GRAPH_TITLE", "Physical memory usage history"),
    ("IDS_LAST_CLEAN", "Last cleaned"),
    ("IDS_NEVER", "never"),
    ("IDS_AUTOREDUCT_STATUS", "Auto clean"),
    ("IDS_AUTOREDUCT_OFF", "off"),
    ("IDS_HOTKEY_PRESS", "Press a key combination..."),
    ("IDS_HOTKEY_NONE", "None"),
    ("IDS_HOTKEY_FAILED", "Could not register hotkey!"),
    ("IDS_UI_SCALE", "Interface scale"),
    ("IDS_SHOW_GRAPH_CHK", "Show usage graph"),
    ("IDS_SHOW_MEMORY_LISTS_CHK", "Show memory lists"),
    ("IDS_REGISTRY_TWEAKS", "Memory management tweaks (registry)"),
    ("IDS_TWEAK_CLEARPAGEFILE", "Clear page file at shutdown"),
    ("IDS_TWEAK_LARGESYSTEMCACHE", "Enable large system cache"),
    ("IDS_TWEAK_DISABLEPAGINGEXECUTIVE", "Disable paging executive"),
    ("IDS_TWEAK_DISABLEPAGECOMBINING", "Disable page combining"),
    ("IDS_TWEAK_REBOOT", "Changes take effect after a reboot."),
    ("IDS_TWEAK_NOT_ADMIN", "Administrator privileges are required to change these options."),
    ("IDS_UPDATE_AVAILABLE", "Update available: version %s"),
    ("IDS_UPDATE_NONE", "No updates available."),
    ("IDS_UPDATE_ERROR", "Update server connection error."),
    ("IDS_UPDATE_CHECKING", "Checking for new releases..."),
    ("IDS_PORTABLE_MODE", "Portable mode"),
    ("IDS_CONFIG_FILE", "Configuration file"),
    ("IDS_OPEN_CONFIG_FOLDER", "Open configuration folder"),
    ("IDS_CLEAN_RESULT", "Last result"),
    ("IDS_CLEAN_FAILED", "Some regions could not be cleaned"),
    ("IDS_SKIPAUC_FAILED", "Could not create the scheduled task."),
    ("IDS_AUTOSTART_FAILED", "Could not update the startup entry."),
    ("IDS_ELEVATED", "Administrator"),
    ("IDS_NOT_ELEVATED", "Standard user"),
    ("IDS_RELAUNCH_ADMIN", "Restart as administrator"),
    ("IDS_TRAY_ICON_PREVIEW", "Preview"),
    ("IDS_ABOUT_TEXT", "Lightweight real-time memory management application.\nRust rewrite of Mem Reduct by Henry++."),
    ("IDS_LICENSE_NOTE", "The original Mem Reduct is licensed under GPL-3.0."),
    ("IDS_SAVE_FAILED", "Could not save the configuration file."),
    ("IDS_REGIONS", "Regions"),
    ("IDS_FREED", "Freed"),
    ("IDS_RUNNING", "Running"),
    ("IDS_UPDATE_TITLE", "Updates"),
    ("IDS_UPDATE_CHANNEL", "Update channel"),
    ("IDS_UPDATE_CHANNEL_HINT", "Beta releases arrive early and may be less stable than stable releases. After switching from beta to stable, an update only arrives once the stable version number is higher than the current one."),
    ("IDS_UPDATE_CHANNEL_STABLE", "Stable"),
    ("IDS_UPDATE_CHANNEL_BETA", "Beta"),
    ("IDS_UPDATE_ROUTE", "Download route"),
    ("IDS_UPDATE_ROUTE_HINT", "Acceleration proxies are provided by third parties, which learn your IP address and the address you request."),
    ("IDS_UPDATE_ROUTE_AUTO", "Automatic (GitHub, proxies)"),
    ("IDS_UPDATE_ROUTE_DIRECT", "GitHub only"),
    ("IDS_UPDATE_ROUTE_PROXY", "Proxy only"),
    ("IDS_UPDATE_PROXY", "Acceleration proxy"),
    ("IDS_UPDATE_PROXY_HINT", "When GitHub cannot be reached, this proxy and the other built-in ones are tried in turn."),
    ("IDS_UPDATE_DOWNLOAD", "Download update"),
];

const ZH: &[(&str, &str)] = &[
    ("IDS_FILE", "文件"),
    ("IDS_SETTINGS", "设置"),
    ("IDS_EXIT", "退出"),
    ("IDS_LANGUAGE", "语言"),
    ("IDS_HELP", "帮助"),
    ("IDS_WEBSITE", "网站"),
    ("IDS_CHECKUPDATES", "检查更新"),
    ("IDS_ABOUT", "关于"),
    ("IDS_TRAY_SHOW", "显示/隐藏"),
    ("IDS_TRAY_DISABLE", "禁用"),
    ("IDS_TRAY_POPUP_1", "清理区域"),
    ("IDS_TRAY_POPUP_2", "超过阈值时清理"),
    ("IDS_TRAY_POPUP_3", "定时清理"),
    ("IDS_CLEAN", "清理内存"),
    ("IDS_CLEANING", "正在清理…"),
    ("IDS_GROUP_1", "物理内存"),
    ("IDS_GROUP_2", "页面文件"),
    ("IDS_GROUP_3", "系统工作集"),
    ("IDS_ITEM_1", "使用率"),
    ("IDS_ITEM_2", "可用"),
    ("IDS_ITEM_3", "总量"),
    ("IDS_SETTINGS_GENERAL", "常规"),
    ("IDS_SETTINGS_MEMORY", "内存清理"),
    ("IDS_SETTINGS_APPEARANCE", "外观"),
    ("IDS_SETTINGS_TRAY", "托盘图标"),
    ("IDS_TITLE_ADVANCED", "高级"),
    ("IDS_OVERVIEW", "概览"),
    ("IDS_CLOSE", "关闭"),
    ("IDS_OK", "确定"),
    ("IDS_CANCEL", "取消"),
    ("IDS_YES", "是"),
    ("IDS_NO", "否"),
    ("IDS_SHOW", "显示"),
    ("IDS_HIDE", "隐藏"),
    ("IDS_TITLE_1", "常规设置"),
    ("IDS_TITLE_2", "语言"),
    ("IDS_TITLE_3", "要清理的内存区域"),
    ("IDS_TITLE_4", "内存管理"),
    ("IDS_TITLE_5", "全局热键"),
    ("IDS_TITLE_6", "样式"),
    ("IDS_TITLE_7", "颜色指示"),
    ("IDS_TITLE_8", "鼠标操作"),
    ("IDS_TITLE_9", "气泡提示"),
    ("IDS_ALWAYSONTOP_CHK", "窗口置顶"),
    ("IDS_LOADONSTARTUP_CHK", "开机自动启动"),
    ("IDS_STARTMINIMIZED_CHK", "启动时最小化"),
    ("IDS_REDUCTCONFIRMATION_CHK", "清理内存前确认"),
    ("IDS_SKIPUACWARNING_CHK", "跳过“用户账户控制”提示"),
    ("IDS_CHECKUPDATES_CHK", "定期检查更新（推荐）"),
    ("IDS_LANGUAGE_HINT", "选择语言："),
    ("IDS_AUTOREDUCTENABLE_CHK", "使用率超过时清理：(%)"),
    ("IDS_AUTOREDUCTINTERVALENABLE_CHK", "定时清理间隔：(分钟)"),
    ("IDS_HOTKEY_CLEAN_CHK", "清理内存："),
    ("IDS_TRAYUSETRANSPARENCY_CHK", "使用透明背景"),
    ("IDS_TRAYSHOWBORDER_CHK", "显示边框"),
    ("IDS_TRAYROUNDCORNERS_CHK", "圆角"),
    ("IDS_TRAYCHANGEBG_CHK", "改变背景色（而不是文字和边框）"),
    ("IDS_TRAYUSEANTIALIASING_CHK", "使用抗锯齿"),
    ("IDS_FONT_HINT", "字体："),
    ("IDS_FONT_FACE", "字体名称"),
    ("IDS_FONT_SIZE", "字体大小"),
    ("IDS_FONT_WEIGHT", "字重"),
    ("IDS_COLOR_TEXT_HINT", "文字颜色"),
    ("IDS_COLOR_BACKGROUND_HINT", "背景颜色"),
    ("IDS_COLOR_WARNING_HINT", "“警告级别”颜色"),
    ("IDS_COLOR_DANGER_HINT", "“危险级别”颜色"),
    ("IDS_TRAYLEVELWARNING_HINT", "“警告级别”起始于：(%)"),
    ("IDS_TRAYLEVELDANGER_HINT", "“危险级别”起始于：(%)"),
    ("IDS_TRAYACTIONSC_HINT", "单击："),
    ("IDS_TRAYACTIONMC_HINT", "中键单击："),
    ("IDS_TRAY_ACTION_1", "显示/隐藏"),
    ("IDS_TRAY_ACTION_2", "清理内存"),
    ("IDS_TRAY_ACTION_3", "打开任务管理器"),
    ("IDS_SHOW_CLEAN_RESULT_CHK", "显示内存清理结果"),
    ("IDS_QUESTION", "确定要清理内存吗？"),
    ("IDS_QUESTION_WARNING", "启用“备用列表”和“已修改页列表”可能会导致电脑卡顿近一分钟左右，确定要启用吗？"),
    ("IDS_QUESTION_FLAG_CHK", "不再询问"),
    ("IDS_STATUS_CLEANED", "内存已释放 %s。"),
    ("IDS_STATUS_NOPRIVILEGES", "需要管理员权限，请以管理员身份运行程序！"),
    ("IDS_RESET", "重置"),
    ("IDS_QUESTION_RESET", "确定要重置所有设置吗？"),
    ("IDS_NOTIFICATIONSOUND_CHK", "启用通知声音"),
    ("IDS_VIEW", "视图"),
    ("IDS_USEDARKTHEME", "使用深色主题"),
    ("IDS_ALLOWSTANDBYLISTCLEANUP_CHK", "自动清理时允许清理“备用列表”和“已修改页列表”"),
    ("IDS_LOGRESULTS_CHK", "将清理结果写入日志文件"),
    ("IDS_MEMREGION_WORKINGSET", "工作集"),
    ("IDS_MEMREGION_SYSTEMFILECACHE", "系统文件缓存"),
    ("IDS_MEMREGION_MODIFIEDFILECACHE", "已修改文件缓存"),
    ("IDS_MEMREGION_MODIFIEDLIST", "已修改页列表"),
    ("IDS_MEMREGION_STANDBYLIST", "备用列表"),
    ("IDS_MEMREGION_STANDBYLISTPRIORITY0", "备用列表（无优先级）"),
    ("IDS_MEMREGION_REGISTRYCACHE", "注册表缓存"),
    ("IDS_MEMREGION_COMBINEMEMORYLISTS", "合并内存列表"),
    ("IDS_MEMORY_LISTS", "内存列表"),
    ("IDS_LIST_ZEROED", "零页"),
    ("IDS_LIST_FREE", "空闲"),
    ("IDS_LIST_MODIFIED", "已修改"),
    ("IDS_LIST_STANDBY", "备用"),
    ("IDS_LIST_STANDBY_LOW", "备用（优先级 0）"),
    ("IDS_GRAPH_TITLE", "物理内存使用率历史"),
    ("IDS_LAST_CLEAN", "上次清理"),
    ("IDS_NEVER", "从未"),
    ("IDS_AUTOREDUCT_STATUS", "自动清理"),
    ("IDS_AUTOREDUCT_OFF", "关闭"),
    ("IDS_HOTKEY_PRESS", "请按下组合键…"),
    ("IDS_HOTKEY_NONE", "无"),
    ("IDS_HOTKEY_FAILED", "无法注册热键！"),
    ("IDS_UI_SCALE", "界面缩放"),
    ("IDS_SHOW_GRAPH_CHK", "显示使用率曲线"),
    ("IDS_SHOW_MEMORY_LISTS_CHK", "显示内存列表"),
    ("IDS_REGISTRY_TWEAKS", "内存管理选项（注册表）"),
    ("IDS_TWEAK_CLEARPAGEFILE", "关机时清理页面文件"),
    ("IDS_TWEAK_LARGESYSTEMCACHE", "启用大系统缓存"),
    ("IDS_TWEAK_DISABLEPAGINGEXECUTIVE", "禁用内核分页"),
    ("IDS_TWEAK_DISABLEPAGECOMBINING", "禁用页面合并"),
    ("IDS_TWEAK_REBOOT", "更改将在重启后生效。"),
    ("IDS_TWEAK_NOT_ADMIN", "修改这些选项需要管理员权限。"),
    ("IDS_UPDATE_AVAILABLE", "有新版本：%s"),
    ("IDS_UPDATE_NONE", "没有可用更新。"),
    ("IDS_UPDATE_ERROR", "连接更新服务器失败。"),
    ("IDS_UPDATE_CHECKING", "正在检查新版本…"),
    ("IDS_PORTABLE_MODE", "便携模式"),
    ("IDS_CONFIG_FILE", "配置文件"),
    ("IDS_OPEN_CONFIG_FOLDER", "打开配置文件夹"),
    ("IDS_CLEAN_RESULT", "上次结果"),
    ("IDS_CLEAN_FAILED", "部分区域清理失败"),
    ("IDS_SKIPAUC_FAILED", "无法创建计划任务。"),
    ("IDS_AUTOSTART_FAILED", "无法更新开机启动项。"),
    ("IDS_ELEVATED", "管理员"),
    ("IDS_NOT_ELEVATED", "标准用户"),
    ("IDS_RELAUNCH_ADMIN", "以管理员身份重启"),
    ("IDS_TRAY_ICON_PREVIEW", "预览"),
    ("IDS_ABOUT_TEXT", "轻量级实时内存管理工具。\n基于 Henry++ 的 Mem Reduct 重写的 Rust 版本。"),
    ("IDS_LICENSE_NOTE", "原版 Mem Reduct 采用 GPL-3.0 许可。"),
    ("IDS_SAVE_FAILED", "无法保存配置文件。"),
    ("IDS_REGIONS", "区域"),
    ("IDS_FREED", "释放"),
    ("IDS_RUNNING", "运行中"),
    ("IDS_UPDATE_TITLE", "更新"),
    ("IDS_UPDATE_CHANNEL", "更新通道"),
    ("IDS_UPDATE_CHANNEL_HINT", "测试版提前提供新功能，稳定性可能不及稳定版。由测试版切换到稳定版后，需等到稳定版的版本号高于当前版本才会更新。"),
    ("IDS_UPDATE_CHANNEL_STABLE", "稳定版"),
    ("IDS_UPDATE_CHANNEL_BETA", "测试版"),
    ("IDS_UPDATE_ROUTE", "下载线路"),
    ("IDS_UPDATE_ROUTE_HINT", "加速代理由第三方提供，可获知本机的 IP 地址及所请求的地址。"),
    ("IDS_UPDATE_ROUTE_AUTO", "自动（GitHub、加速代理）"),
    ("IDS_UPDATE_ROUTE_DIRECT", "直连 GitHub"),
    ("IDS_UPDATE_ROUTE_PROXY", "仅加速代理"),
    ("IDS_UPDATE_PROXY", "加速代理"),
    ("IDS_UPDATE_PROXY_HINT", "GitHub 连接失败时，依次尝试此代理和其他内置代理。"),
    ("IDS_UPDATE_DOWNLOAD", "下载更新"),
];

fn table_to_map(table: &[(&str, &str)]) -> HashMap<String, String> {
    table
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[derive(Clone, Debug)]
pub struct Lang {
    pub name: String,
    map: HashMap<String, String>,
}

impl Lang {
    pub fn english() -> Self {
        Self {
            name: ENGLISH.to_string(),
            map: table_to_map(EN),
        }
    }

    fn builtin(name: &str) -> Option<Self> {
        match name {
            ENGLISH => Some(Self::english()),
            CHINESE => Some(Self {
                name: CHINESE.to_string(),
                map: table_to_map(ZH),
            }),
            _ => None,
        }
    }

    /// Load a language by name: built-in first, then `i18n\<name>.ini` next
    /// to the executable, falling back to English.
    pub fn load(name: &str) -> Self {
        if let Some(lang) = Self::builtin(name) {
            return lang;
        }
        if let Some(lang) = Self::load_file(&util::exe_dir().join("i18n").join(format!("{name}.ini"))) {
            return lang;
        }
        Self::english()
    }

    fn load_file(path: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut name: Option<String> = None;
        let mut map = HashMap::new();
        for raw in text.lines() {
            let line = raw.trim().trim_start_matches('\u{feff}');
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                if name.is_none() {
                    name = Some(line[1..line.len() - 1].to_string());
                }
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                map.insert(key.trim().to_string(), value.trim().to_string());
            }
        }
        let name = name?;
        // Start from English so a partial translation still shows every string.
        let mut base = table_to_map(EN);
        base.extend(map);
        Some(Self { name, map: base })
    }

    pub fn t(&self, key: &str) -> String {
        match self.map.get(key) {
            Some(v) => v.clone(),
            None => EN
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
                .unwrap_or_else(|| key.to_string()),
        }
    }

    /// Translate and substitute a single `%s` placeholder.
    pub fn t_fmt(&self, key: &str, arg: &str) -> String {
        self.t(key).replace("%s", arg)
    }
}

/// Built-in languages plus every language file found in `i18n\`.
pub fn available() -> Vec<String> {
    let mut names = vec![ENGLISH.to_string(), CHINESE.to_string()];
    let dir = util::exe_dir().join("i18n");
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut extra: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .map(|x| x.eq_ignore_ascii_case("ini"))
                    .unwrap_or(false)
            })
            .filter_map(|e| Lang::load_file(&e.path()).map(|l| l.name))
            .filter(|n| !names.contains(n))
            .collect();
        extra.sort();
        names.extend(extra);
    }
    names
}

/// IDS key for a cleaning region bit.
pub fn region_key(region: u32) -> &'static str {
    match region {
        crate::native::cleaner::WORKING_SET => "IDS_MEMREGION_WORKINGSET",
        crate::native::cleaner::SYSTEM_FILE_CACHE => "IDS_MEMREGION_SYSTEMFILECACHE",
        crate::native::cleaner::MODIFIED_FILE_CACHE => "IDS_MEMREGION_MODIFIEDFILECACHE",
        crate::native::cleaner::MODIFIED_LIST => "IDS_MEMREGION_MODIFIEDLIST",
        crate::native::cleaner::STANDBY_LIST => "IDS_MEMREGION_STANDBYLIST",
        crate::native::cleaner::STANDBY_PRIORITY0_LIST => "IDS_MEMREGION_STANDBYLISTPRIORITY0",
        crate::native::cleaner::REGISTRY_CACHE => "IDS_MEMREGION_REGISTRYCACHE",
        crate::native::cleaner::COMBINE_MEMORY_LISTS => "IDS_MEMREGION_COMBINEMEMORYLISTS",
        _ => "IDS_REGIONS",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_carry_the_same_keys() {
        let en: Vec<&str> = EN.iter().map(|(key, _)| *key).collect();
        let zh: Vec<&str> = ZH.iter().map(|(key, _)| *key).collect();
        for key in &en {
            assert!(zh.contains(key), "{key} is missing from the Chinese table");
        }
        for key in &zh {
            assert!(en.contains(key), "{key} is missing from the English table");
        }
    }

    #[test]
    fn no_translation_is_empty() {
        for (key, value) in EN.iter().chain(ZH.iter()) {
            assert!(!value.trim().is_empty(), "{key} has no text");
        }
    }

    #[test]
    fn an_unknown_key_falls_back_to_itself() {
        assert_eq!(Lang::english().t("IDS_DOES_NOT_EXIST"), "IDS_DOES_NOT_EXIST");
    }

    #[test]
    fn the_placeholder_is_replaced() {
        for name in [ENGLISH, CHINESE] {
            let text = Lang::load(name).t_fmt("IDS_UPDATE_AVAILABLE", "0.1.5");
            assert!(text.contains("0.1.5"), "{name}: {text}");
            assert!(!text.contains("%s"), "{name}: {text}");
        }
    }

    #[test]
    fn every_region_has_a_name() {
        let lang = Lang::english();
        for (bit, _) in crate::native::cleaner::REGIONS {
            let key = region_key(bit);
            assert_ne!(key, "IDS_REGIONS", "region {bit:#04x} has no key");
            assert_ne!(lang.t(key), key, "region {bit:#04x} has no text");
        }
    }

    #[test]
    fn the_built_in_languages_are_offered() {
        let names = available();
        assert!(names.contains(&ENGLISH.to_string()));
        assert!(names.contains(&CHINESE.to_string()));
        assert_eq!(Lang::load("no such language").name, ENGLISH);
    }
}
