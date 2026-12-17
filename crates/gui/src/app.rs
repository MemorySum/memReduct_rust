//! Application state, background jobs and the glue between the window, the
//! tray icon and the global hotkey.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use gpui::{Context, Subscription, Window};
use memreduct_core::config::Config;
use memreduct_core::hotkey::{self, HotkeyHandle};
use memreduct_core::i18n::{self, Lang};
use memreduct_core::icon::{self, IconStyle};
use memreduct_core::native::{self, CleanOutcome, CleanSource, MemoryInfo, cleaner};
use memreduct_core::settings::{self, Settings};
use memreduct_core::tray::{self, MenuEntry, TrayEvent, TrayHandle};
use memreduct_core::util::to_wide;
use memreduct_core::{APP_NAME, APP_WEBSITE, autostart, logging, skipuac, update, util};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::theme::Theme;
use crate::widgets;
use crate::{pages, win};

/// Logical client size of the main window.
pub const WINDOW_SIZE: (f32, f32) = (900.0, 640.0);

pub const HOTKEY_ID_CLEAN: u32 = 1;
const CMD_LIMIT_DISABLE: u32 = 200;
const CMD_LIMIT_BASE: u32 = 201;
const CMD_INTERVAL_DISABLE: u32 = 300;
const CMD_INTERVAL_BASE: u32 = 301;
const MAX_SUBMENU_ITEMS: u32 = 13;

const TICK: Duration = Duration::from_millis(250);
const REFRESH: Duration = Duration::from_millis(1000);
const TRAY_CLICK_DEBOUNCE: Duration = Duration::from_millis(400);

/// The pages of the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Overview,
    General,
    Memory,
    Appearance,
    Tray,
    Advanced,
}

/// What the modal overlay currently shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dialog {
    ConfirmClean { regions: String },
    ConfirmReset,
    ConfirmFreeze { region: u32 },
    Message { title: String, text: String },
    /// A new version waits, with the page it is downloaded from.
    Update { title: String, text: String, url: String },
    About,
}

pub enum Event {
    Tray(TrayEvent),
    Hotkey(u32),
}

enum TrayAction {
    Single,
    Middle,
}

pub struct AppView {
    pub config: Config,
    pub settings: Settings,
    pub lang: Lang,
    pub languages: Vec<String>,
    pub config_path: String,
    pub portable: bool,
    pub page: Page,
    pub dialog: Option<Dialog>,
    pub dont_ask: bool,
    pub freeze_warned: bool,
    pub tweaks: Vec<(&'static str, bool)>,
    pub elevated: bool,
    pub os_version: (u32, u32, u32),
    pub hotkey_capture: bool,
    pub last_clean: String,
    pub update_status: String,
    pub cleaning: bool,
    pub info: MemoryInfo,
    pub history: Vec<f32>,
    pub open_select: Option<&'static str>,
    pub open_color: Option<&'static str>,
    pub font_names: Vec<String>,
    pub theme: Theme,

    hwnd: Option<HWND>,
    tray: Option<TrayHandle>,
    hotkey: Option<HotkeyHandle>,
    clean_rx: Option<Receiver<CleanOutcome>>,
    clean_source: CleanSource,
    update_rx: Option<Receiver<Result<update::Release, String>>>,
    icon_key: Option<(u32, IconStyle)>,
    main_visible: bool,
    /// The window is created hidden, so it still has to be placed the first
    /// time it is shown.
    needs_placement: bool,
    exiting: bool,
    limits: Vec<u32>,
    intervals: Vec<u32>,
    last_tray_click: Option<Instant>,
    last_refresh: Instant,
    _subscriptions: Vec<Subscription>,
}

impl AppView {
    pub fn new(
        config: Config,
        settings: Settings,
        hwnd: Option<HWND>,
        cx: &mut Context<Self>,
    ) -> Self {
        let start_minimized = settings.start_minimized;
        let check_updates = settings.check_updates;
        let config_path = config.path.display().to_string();
        let portable = config.portable;
        let lang = Lang::load(&settings.language);
        let font_names = cx.text_system().all_font_names();
        let theme = Theme::new(settings.use_dark_theme);

        let (event_tx, event_rx) = async_channel::unbounded::<Event>();

        let tray = {
            let (tx, rx) = channel::<TrayEvent>();
            match TrayHandle::spawn(tx) {
                Ok(handle) => {
                    let event_tx = event_tx.clone();
                    thread::spawn(move || {
                        while let Ok(event) = rx.recv() {
                            if event_tx.send_blocking(Event::Tray(event)).is_err() {
                                break;
                            }
                        }
                    });
                    Some(handle)
                }
                Err(_) => None,
            }
        };

        let hotkey = {
            let (tx, rx) = channel::<u32>();
            match HotkeyHandle::spawn(tx) {
                Ok(handle) => {
                    let event_tx = event_tx.clone();
                    thread::spawn(move || {
                        while let Ok(id) = rx.recv() {
                            if event_tx.send_blocking(Event::Hotkey(id)).is_err() {
                                break;
                            }
                        }
                    });
                    Some(handle)
                }
                Err(_) => None,
            }
        };

        let mut view = Self {
            config,
            settings,
            lang,
            languages: i18n::available(),
            config_path,
            portable,
            page: Page::Overview,
            dialog: None,
            dont_ask: false,
            freeze_warned: false,
            tweaks: native::tweaks::states(),
            elevated: native::is_elevated(),
            os_version: native::os_version(),
            hotkey_capture: false,
            last_clean: String::new(),
            update_status: String::new(),
            cleaning: false,
            info: native::query(),
            history: Vec::new(),
            open_select: None,
            open_color: None,
            font_names,
            theme,
            hwnd,
            tray,
            hotkey,
            clean_rx: None,
            clean_source: CleanSource::Manual,
            update_rx: None,
            icon_key: None,
            main_visible: !start_minimized,
            needs_placement: true,
            exiting: false,
            limits: Vec::new(),
            intervals: Vec::new(),
            last_tray_click: None,
            last_refresh: Instant::now(),
            _subscriptions: Vec::new(),
        };

        widgets::set_scale(view.settings.ui_scale);
        view.apply_window_icon();
        view.apply_always_on_top();
        view.apply_hotkey(cx);
        view.rebuild_tray_menu();
        view.refresh();

        if check_updates {
            view.start_update_check();
        }

        let subscription = cx.observe_keystrokes(|this, event, _window, cx| {
            this.on_keystroke(event, cx);
        });
        view._subscriptions.push(subscription);

        cx.spawn(async move |this, cx| {
            while let Ok(event) = event_rx.recv().await {
                if this.update(cx, |this, cx| this.on_event(event, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        view
    }

    // ------------------------------------------------------------------ ticking

    fn tick(&mut self, cx: &mut Context<Self>) {
        self.poll_jobs(cx);

        if self.last_refresh.elapsed() >= REFRESH {
            self.last_refresh = Instant::now();
            self.refresh();
        }

        cx.notify();
    }

    fn on_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Tray(event) => self.on_tray_event(event, cx),
            Event::Hotkey(id) => {
                if id == HOTKEY_ID_CLEAN {
                    self.request_clean(CleanSource::Hotkey, cx);
                }
            }
        }
        cx.notify();
    }

    fn poll_jobs(&mut self, cx: &mut Context<Self>) {
        let finished = self.clean_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(outcome) = finished {
            self.clean_rx = None;
            self.finish_clean(outcome, cx);
        }

        let checked = self.update_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(result) = checked {
            self.update_rx = None;
            self.finish_update(result, cx);
        }
    }

    fn refresh(&mut self) {
        self.info = native::query();
        self.history.push(self.info.physical.percent_f as f32);
        if self.history.len() > crate::graph::SLOTS {
            let excess = self.history.len() - crate::graph::SLOTS;
            self.history.drain(..excess);
        }

        self.update_tray_icon();
        self.update_tooltip();
        self.check_autoreduct();
    }

    // -------------------------------------------------------------- keystrokes

    fn on_keystroke(&mut self, event: &gpui::KeystrokeEvent, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;

        if self.hotkey_capture {
            if keystroke.key == "escape" {
                self.hotkey_capture = false;
                cx.notify();
                return;
            }
            if let Some(vk) = key_to_vk(&keystroke.key) {
                let modifiers = &keystroke.modifiers;
                self.settings.hotkey_clean = hotkey::encode_hotkey(
                    modifiers.shift,
                    modifiers.control,
                    modifiers.alt,
                    vk,
                );
                self.hotkey_capture = false;
                self.save_config(cx);
                self.apply_hotkey(cx);
                cx.notify();
            }
            return;
        }

        if keystroke.modifiers.control || keystroke.modifiers.alt || keystroke.modifiers.shift {
            return;
        }

        match keystroke.key.as_str() {
            "f1" => self.dialog = Some(Dialog::About),
            "f2" => self.page = Page::General,
            _ => return,
        }
        cx.notify();
    }

    // ------------------------------------------------------------------- tray

    fn on_tray_event(&mut self, event: TrayEvent, cx: &mut Context<Self>) {
        match event {
            TrayEvent::LeftClick | TrayEvent::LeftDoubleClick => {
                // A double click also reports a single click; act once.
                let now = Instant::now();
                if let Some(last) = self.last_tray_click {
                    if now.duration_since(last) < TRAY_CLICK_DEBOUNCE {
                        return;
                    }
                }
                self.last_tray_click = Some(now);
                self.tray_action(TrayAction::Single, cx);
            }
            TrayEvent::MiddleClick => self.tray_action(TrayAction::Middle, cx),
            TrayEvent::Menu(id) => self.on_tray_menu(id, cx),
        }
    }

    fn tray_action(&mut self, which: TrayAction, cx: &mut Context<Self>) {
        let action = match which {
            TrayAction::Single => self.settings.tray_action_dc,
            TrayAction::Middle => self.settings.tray_action_mc,
        };

        match action {
            1 => self.request_clean(CleanSource::Manual, cx),
            2 => {
                let _ = std::process::Command::new("taskmgr.exe").spawn();
            }
            _ => self.toggle_main(),
        }
    }

    fn on_tray_menu(&mut self, id: u32, cx: &mut Context<Self>) {
        match id {
            tray::CMD_SHOW => self.toggle_main(),
            tray::CMD_CLEAN => self.request_clean(CleanSource::Manual, cx),
            tray::CMD_SETTINGS => {
                self.page = Page::General;
                self.set_main_visible(true);
            }
            tray::CMD_WEBSITE => open_path(APP_WEBSITE),
            tray::CMD_ABOUT => {
                self.dialog = Some(Dialog::About);
                self.set_main_visible(true);
            }
            tray::CMD_EXIT => self.exit(cx),
            CMD_LIMIT_DISABLE => {
                self.settings.autoreduct_enable = false;
                self.after_tray_setting_change(cx);
            }
            CMD_INTERVAL_DISABLE => {
                self.settings.autoreduct_interval_enable = false;
                self.after_tray_setting_change(cx);
            }
            _ => {
                if id >= CMD_LIMIT_BASE && id < CMD_LIMIT_BASE + MAX_SUBMENU_ITEMS {
                    let index = (id - CMD_LIMIT_BASE) as usize;
                    if let Some(value) = self.limits.get(index).copied() {
                        self.settings.autoreduct_enable = true;
                        self.settings.autoreduct_value = value;
                    }
                    self.after_tray_setting_change(cx);
                } else if id >= CMD_INTERVAL_BASE && id < CMD_INTERVAL_BASE + MAX_SUBMENU_ITEMS {
                    let index = (id - CMD_INTERVAL_BASE) as usize;
                    if let Some(value) = self.intervals.get(index).copied() {
                        self.settings.autoreduct_interval_enable = true;
                        self.settings.autoreduct_interval_value = value;
                    }
                    self.after_tray_setting_change(cx);
                } else if id >= tray::CMD_REGION_BASE && id <= tray::CMD_REGION_BASE + 0xFF {
                    let bit = id - tray::CMD_REGION_BASE;
                    if self.settings.reduct_mask & bit != 0 {
                        self.settings.reduct_mask &= !bit;
                    } else {
                        self.settings.reduct_mask |= bit;
                    }
                    self.after_tray_setting_change(cx);
                }
            }
        }
    }

    fn after_tray_setting_change(&mut self, cx: &mut Context<Self>) {
        self.save_config(cx);
        self.rebuild_tray_menu();
    }

    pub fn rebuild_tray_menu(&mut self) {
        let (entries, limits, intervals) = build_tray_menu(self);
        self.limits = limits;
        self.intervals = intervals;
        if let Some(tray) = &self.tray {
            tray.set_menu(entries);
        }
    }

    /// Redraws the tray icon and the window icon after a style change.
    pub fn refresh_icon(&mut self) {
        self.icon_key = None;
        self.update_tray_icon();
        self.apply_window_icon();
    }

    fn update_tray_icon(&mut self) {
        let percent = self.info.physical.percent;
        let style = IconStyle::from(&self.settings);
        let key = (percent, style.clone());
        if self.icon_key.as_ref() == Some(&key) {
            return;
        }

        let pixels = icon::render(percent, &style, icon::system_icon_size());
        if let Some(tray) = &self.tray {
            tray.set_icon(pixels.rgba, pixels.width, pixels.height);
        }
        self.icon_key = Some(key);
    }

    fn update_tooltip(&mut self) {
        let text = format!(
            "{}: {:.2}%\n{}: {:.2}%\n{}: {:.2}%",
            self.lang.t("IDS_GROUP_1"),
            self.info.physical.percent_f,
            self.lang.t("IDS_GROUP_2"),
            self.info.pagefile.percent_f,
            self.lang.t("IDS_GROUP_3"),
            self.info.system_cache.percent_f
        );
        if let Some(tray) = &self.tray {
            tray.set_tooltip(text);
        }
    }

    // --------------------------------------------------------------- cleaning

    fn effective_mask(settings: &Settings, source: CleanSource) -> u32 {
        let mut mask = settings.reduct_mask;
        if source == CleanSource::Auto && !settings.allow_standby_list_cleanup {
            mask &= !cleaner::MASK_FREEZES;
        }
        mask
    }

    pub fn request_clean(&mut self, source: CleanSource, cx: &mut Context<Self>) {
        if self.clean_rx.is_some() {
            return;
        }

        let confirm = source == CleanSource::Manual && self.settings.show_reduct_confirmation;
        if confirm {
            let mask = Self::effective_mask(&self.settings, source);
            let regions = region_list_text(self, mask);
            if self.dialog.is_none() {
                self.dialog = Some(Dialog::ConfirmClean { regions });
            }
            return;
        }

        self.start_clean(source);
        cx.notify();
    }

    /// The user accepted the confirmation dialog.
    pub fn confirm_clean(&mut self, cx: &mut Context<Self>) {
        if self.dont_ask {
            self.settings.show_reduct_confirmation = false;
            self.save_config(cx);
        }
        self.dont_ask = false;
        self.dialog = None;
        self.start_clean(CleanSource::Manual);
        cx.notify();
    }

    fn start_clean(&mut self, source: CleanSource) {
        if self.clean_rx.is_some() {
            return;
        }

        let mask = Self::effective_mask(&self.settings, source);
        self.cleaning = true;

        let (tx, rx) = channel();
        self.clean_rx = Some(rx);
        self.clean_source = source;

        thread::spawn(move || {
            let outcome = native::clean(mask);
            let _ = tx.send(outcome);
        });
    }

    fn finish_clean(&mut self, outcome: CleanOutcome, cx: &mut Context<Self>) {
        let freed = util::format_bytes(outcome.freed);
        self.cleaning = false;
        self.settings.statistic_last_reduct = util::now_unix();

        // The result line stays short: the region list and the failure notice
        // are noise in the window and in the balloon.
        let text = self.lang.t_fmt("IDS_STATUS_CLEANED", &freed);

        if self.settings.balloon_clean_results {
            if let Some(tray) = &self.tray {
                tray.show_balloon(APP_NAME, &text, self.settings.notifications_sound);
            }
        }

        if self.settings.log_clean_results {
            let path = self.log_path();
            logging::append(&path, &format!("{}: {}", self.clean_source.label(), freed));
        }

        self.last_clean = text;
        self.save_config(cx);
        self.refresh();
    }

    fn check_autoreduct(&mut self) {
        if self.clean_rx.is_some() || !self.elevated {
            return;
        }

        let elapsed = util::now_unix() - self.settings.statistic_last_reduct;
        let mut should_clean = false;
        if self.settings.autoreduct_enable
            && self.info.physical.percent >= self.settings.autoreduct_value
            && elapsed >= settings::AUTOREDUCT_COOLDOWN
        {
            should_clean = true;
        }
        if !should_clean
            && self.settings.autoreduct_interval_enable
            && elapsed >= i64::from(self.settings.autoreduct_interval_value) * 60
        {
            should_clean = true;
        }

        if should_clean {
            self.start_clean(CleanSource::Auto);
        }
    }

    fn log_path(&self) -> PathBuf {
        self.config
            .path
            .parent()
            .map(|dir| dir.join("memreduct.log"))
            .unwrap_or_else(|| PathBuf::from("memreduct.log"))
    }

    // ---------------------------------------------------------------- updates

    pub fn start_update_check(&mut self) {
        if self.update_rx.is_some() {
            return;
        }

        self.update_status = self.lang.t("IDS_UPDATE_CHECKING");
        let update_channel = self.settings.update_channel;
        let route = self.settings.update_route;
        let proxy = self.settings.update_proxy.clone();

        let (tx, rx) = channel();
        self.update_rx = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(update::check(update_channel, route, &proxy));
        });
    }

    fn finish_update(&mut self, result: Result<update::Release, String>, cx: &mut Context<Self>) {
        let title = self.lang.t("IDS_CHECKUPDATES");
        match &result {
            Ok(release) if update::is_newer(&release.version, memreduct_core::APP_VERSION) => {
                let text = self.lang.t_fmt("IDS_UPDATE_AVAILABLE", &release.version);
                let url = update::download_url(
                    release,
                    self.settings.update_route,
                    &self.settings.update_proxy,
                );
                self.update_status = text.clone();
                self.dialog = Some(Dialog::Update { title, text, url });
            }
            Ok(_) => {
                let text = self.lang.t("IDS_UPDATE_NONE");
                self.update_status = text.clone();
                self.dialog = Some(Dialog::Message { title, text });
            }
            Err(_) => {
                let text = self.lang.t("IDS_UPDATE_ERROR");
                self.update_status = text.clone();
                self.dialog = Some(Dialog::Message { title, text });
            }
        }
        cx.notify();
    }

    // --------------------------------------------------------------- settings

    pub fn save_config(&mut self, cx: &mut Context<Self>) {
        let snapshot = self.settings.clone();
        snapshot.save(&mut self.config);
        if let Err(error) = self.config.save() {
            let title = self.lang.t("IDS_SAVE_FAILED");
            self.dialog = Some(Dialog::Message {
                title,
                text: error.to_string(),
            });
            cx.notify();
        }
    }

    pub fn show_message(&mut self, title: String, text: String) {
        self.dialog = Some(Dialog::Message { title, text });
    }

    pub fn apply_theme(&mut self) {
        self.theme = Theme::new(self.settings.use_dark_theme);
        widgets::set_scale(self.settings.ui_scale);
    }

    fn apply_window_icon(&mut self) {
        let Some(hwnd) = self.hwnd else {
            return;
        };
        let style = IconStyle::from(&self.settings);
        let pixels = icon::render(self.info.physical.percent, &style, 64);
        // SAFETY: the handle belongs to the window this view renders into.
        unsafe {
            win::set_icon(hwnd, &pixels.rgba, pixels.width, pixels.height);
        }
    }

    pub fn apply_always_on_top(&mut self) {
        if let Some(hwnd) = self.hwnd {
            win::set_topmost(hwnd, self.settings.always_on_top);
        }
    }

    pub fn apply_language(&mut self) {
        self.lang = Lang::load(&self.settings.language);
        self.rebuild_tray_menu();
        self.update_tooltip();
    }

    pub fn apply_hotkey(&mut self, cx: &mut Context<Self>) {
        let enabled = self.settings.hotkey_clean_enable;
        let code = self.settings.hotkey_clean;

        let Some(handle) = &self.hotkey else {
            return;
        };
        handle.unregister_all();

        if enabled && code != 0 && !handle.register(HOTKEY_ID_CLEAN, code) {
            let title = self.lang.t("IDS_HOTKEY_FAILED");
            self.show_message(title, hotkey::format_hotkey(code));
            cx.notify();
        }
    }

    pub fn apply_autostart(&mut self) {
        let enable = self.settings.load_on_startup;
        let via_task = self.settings.skip_uac_warning;

        if let Err(error) = autostart::set_enabled(enable, via_task) {
            let title = self.lang.t("IDS_AUTOSTART_FAILED");
            self.show_message(title, error);
        }
    }

    pub fn apply_skip_uac(&mut self, cx: &mut Context<Self>) {
        let enable = self.settings.skip_uac_warning;
        let result = if enable {
            skipuac::enable()
        } else {
            skipuac::disable()
        };

        if let Err(error) = result {
            let title = self.lang.t("IDS_SKIPAUC_FAILED");
            self.show_message(title, error);
            self.settings.skip_uac_warning = !enable;
            self.save_config(cx);
        }

        self.apply_autostart();
    }

    pub fn reset_settings(&mut self, cx: &mut Context<Self>) {
        self.settings = Settings::default();

        self.save_config(cx);
        self.apply_theme();
        self.apply_language();
        self.apply_always_on_top();
        self.apply_hotkey(cx);
        self.apply_skip_uac(cx);
        self.rebuild_tray_menu();
        self.icon_key = None;
        self.update_tray_icon();
        self.apply_window_icon();
    }

    // ---------------------------------------------------------------- windows

    pub fn set_main_visible(&mut self, visible: bool) {
        self.main_visible = visible;
        if let Some(hwnd) = self.hwnd {
            if visible && self.needs_placement {
                self.needs_placement = false;
                win::show_centered(hwnd, WINDOW_SIZE.0, WINDOW_SIZE.1);
            } else {
                win::show(hwnd, visible);
            }
        }
    }

    pub fn toggle_main(&mut self) {
        let visible = !self.main_visible;
        self.set_main_visible(visible);
    }

    /// Closing the window hides it to the tray, like the original.
    pub fn on_close_requested(&mut self) {
        if self.exiting {
            return;
        }
        self.set_main_visible(false);
    }

    pub fn exit(&mut self, cx: &mut Context<Self>) {
        self.save_config(cx);
        self.exiting = true;
        cx.quit();
    }

    pub fn open_website(&mut self) {
        open_path(APP_WEBSITE);
    }

    pub fn open_url(&mut self, url: &str) {
        open_path(url);
    }

    pub fn open_config_folder(&mut self) {
        if let Some(dir) = self.config.path.parent() {
            open_path(&dir.display().to_string());
        }
    }
}

impl gpui::Render for AppView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        widgets::set_scale(self.settings.ui_scale);
        pages::render(self, cx)
    }
}

/// Names the memory regions the given mask selects, as shown by the
/// confirmation dialog.
pub fn region_list_text(view: &AppView, mask: u32) -> String {
    let mut lines = Vec::new();
    for (bit, _) in cleaner::REGIONS {
        if mask & bit == 0 {
            continue;
        }
        let mut name = view.lang.t(i18n::region_key(bit));
        if bit == cleaner::MODIFIED_LIST || bit == cleaner::STANDBY_LIST {
            name.push('*');
        }
        if bit == cleaner::REGISTRY_CACHE {
            name = format!("{name} (win8.1+)");
        }
        if bit == cleaner::COMBINE_MEMORY_LISTS {
            name = format!("{name} (win10+)");
        }
        lines.push(format!("- {name}"));
    }
    lines.join("\n")
}

pub fn region_name(view: &AppView, bit: u32) -> String {
    let mut name = view.lang.t(i18n::region_key(bit));
    if bit == cleaner::MODIFIED_LIST || bit == cleaner::STANDBY_LIST {
        name.push('*');
    }
    if bit == cleaner::REGISTRY_CACHE {
        name = format!("{name} (win8.1+)");
    }
    if bit == cleaner::COMBINE_MEMORY_LISTS {
        name = format!("{name} (win10+)");
    }
    name
}

pub fn region_enabled(view: &AppView, bit: u32) -> bool {
    if !view.elevated {
        return false;
    }
    let (major, minor, _) = view.os_version;
    match bit {
        cleaner::REGISTRY_CACHE => (major, minor) >= (6, 3),
        cleaner::COMBINE_MEMORY_LISTS => major >= 10,
        _ => true,
    }
}

/// Values offered by the "clean when above" and "clean every" tray submenus:
/// every multiple of ten plus the neighbourhood of the current value.
fn generate_values(value: u32, max: u32) -> Vec<u32> {
    let mut values: Vec<u32> = (1..9).map(|index| index * 10).collect();
    let start = if value > 2 { value - 2 } else { 1 };
    for candidate in start..=value + 2 {
        if candidate >= 5 {
            values.push(candidate);
        }
    }
    values.retain(|v| *v > 0 && *v <= max);
    values.sort_unstable();
    values.dedup();
    values.truncate(MAX_SUBMENU_ITEMS as usize);
    values
}

fn build_tray_menu(view: &AppView) -> (Vec<MenuEntry>, Vec<u32>, Vec<u32>) {
    let lang = &view.lang;
    let elevated = view.elevated;
    let (major, minor, _) = view.os_version;
    let settings = &view.settings;

    let mut regions = Vec::new();
    for (bit, _) in cleaner::REGIONS {
        let name = region_name(view, bit);
        let enabled = elevated
            && !(bit == cleaner::REGISTRY_CACHE && (major, minor) < (6, 3))
            && !(bit == cleaner::COMBINE_MEMORY_LISTS && major < 10);

        regions.push(MenuEntry::Item {
            id: tray::CMD_REGION_BASE + bit,
            text: name,
            checked: settings.reduct_mask & bit != 0,
            enabled,
        });
    }

    let limits = generate_values(settings.autoreduct_value, 99);
    let mut limit_items = vec![MenuEntry::Item {
        id: CMD_LIMIT_DISABLE,
        text: lang.t("IDS_TRAY_DISABLE"),
        checked: !settings.autoreduct_enable,
        enabled: elevated,
    }];
    for (index, value) in limits.iter().enumerate() {
        limit_items.push(MenuEntry::Item {
            id: CMD_LIMIT_BASE + index as u32,
            text: format!("{value}%"),
            checked: settings.autoreduct_enable && settings.autoreduct_value == *value,
            enabled: elevated,
        });
    }

    let intervals = generate_values(settings.autoreduct_interval_value, 1440);
    let mut interval_items = vec![MenuEntry::Item {
        id: CMD_INTERVAL_DISABLE,
        text: lang.t("IDS_TRAY_DISABLE"),
        checked: !settings.autoreduct_interval_enable,
        enabled: elevated,
    }];
    for (index, value) in intervals.iter().enumerate() {
        interval_items.push(MenuEntry::Item {
            id: CMD_INTERVAL_BASE + index as u32,
            text: format!("{value} min."),
            checked: settings.autoreduct_interval_enable
                && settings.autoreduct_interval_value == *value,
            enabled: elevated,
        });
    }

    let entries = vec![
        MenuEntry::item(tray::CMD_SHOW, lang.t("IDS_TRAY_SHOW")),
        MenuEntry::Separator,
        MenuEntry::item(tray::CMD_CLEAN, format!("{}...", lang.t("IDS_CLEAN"))),
        MenuEntry::Separator,
        MenuEntry::Submenu {
            text: lang.t("IDS_TRAY_POPUP_1"),
            items: regions,
        },
        MenuEntry::Submenu {
            text: lang.t("IDS_TRAY_POPUP_2"),
            items: limit_items,
        },
        MenuEntry::Submenu {
            text: lang.t("IDS_TRAY_POPUP_3"),
            items: interval_items,
        },
        MenuEntry::Separator,
        MenuEntry::item(tray::CMD_SETTINGS, format!("{}...", lang.t("IDS_SETTINGS"))),
        MenuEntry::Separator,
        MenuEntry::item(tray::CMD_WEBSITE, lang.t("IDS_WEBSITE")),
        MenuEntry::item(tray::CMD_ABOUT, lang.t("IDS_ABOUT")),
        MenuEntry::Separator,
        MenuEntry::item(tray::CMD_EXIT, lang.t("IDS_EXIT")),
    ];

    (entries, limits, intervals)
}

fn key_to_vk(key: &str) -> Option<u32> {
    let vk = match key {
        "f1" => 0x70,
        "f2" => 0x71,
        "f3" => 0x72,
        "f4" => 0x73,
        "f5" => 0x74,
        "f6" => 0x75,
        "f7" => 0x76,
        "f8" => 0x77,
        "f9" => 0x78,
        "f10" => 0x79,
        "f11" => 0x7A,
        "f12" => 0x7B,
        "f13" => 0x7C,
        "f14" => 0x7D,
        "f15" => 0x7E,
        "f16" => 0x7F,
        "f17" => 0x80,
        "f18" => 0x81,
        "f19" => 0x82,
        "f20" => 0x83,
        "f21" => 0x84,
        "f22" => 0x85,
        "f23" => 0x86,
        "f24" => 0x87,
        "space" => 0x20,
        "enter" => 0x0D,
        "tab" => 0x09,
        "backspace" => 0x08,
        "delete" => 0x2E,
        "insert" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "up" => 0x26,
        "down" => 0x28,
        "left" => 0x25,
        "right" => 0x27,
        other => {
            let mut chars = other.chars();
            let first = chars.next()?;
            if chars.next().is_some() || !first.is_ascii_alphanumeric() {
                return None;
            }
            first.to_ascii_uppercase() as u32
        }
    };
    Some(vk)
}

pub fn open_path(target: &str) {
    let verb = to_wide("open");
    let file = to_wide(target);
    // SAFETY: every pointer refers to a NUL-terminated buffer that outlives
    // the call, and the shell owns the result.
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}
