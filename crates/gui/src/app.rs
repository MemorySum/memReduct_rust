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
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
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
    /// Nothing outside the process is touched: no cleaning, no registry or
    /// task changes, no browser, no relaunch. Only the tests set this.
    pub dry_run: bool,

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

        let mut view = Self::build(config, settings, hwnd, tray, hotkey, cx);

        view.apply_window_icon();
        view.apply_always_on_top();
        view.apply_hotkey(cx);
        view.rebuild_tray_menu();
        view.refresh();

        if view.settings.check_updates {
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

    /// The state on its own: no window handle, no tray icon, no hotkey thread
    /// and none of the background jobs.
    fn build(
        config: Config,
        settings: Settings,
        hwnd: Option<HWND>,
        tray: Option<TrayHandle>,
        hotkey: Option<HotkeyHandle>,
        cx: &mut Context<Self>,
    ) -> Self {
        let start_minimized = settings.start_minimized;
        let config_path = config.path.display().to_string();
        let portable = config.portable;
        let lang = Lang::load(&settings.language);
        let font_names = cx.text_system().all_font_names();
        let theme = Theme::new(settings.use_dark_theme);

        let view = Self {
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
            dry_run: false,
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
        view
    }

    /// A view for the tests: the state without anything that reaches outside
    /// the process.
    #[cfg(test)]
    pub fn new_for_test(config: Config, settings: Settings, cx: &mut Context<Self>) -> Self {
        let mut view = Self::build(config, settings, None, None, None, cx);
        view.dry_run = true;
        view.rebuild_tray_menu();
        view.refresh();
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
                if !self.dry_run {
                    let _ = std::process::Command::new("taskmgr.exe").spawn();
                }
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
            tray::CMD_WEBSITE => {
                if !self.dry_run {
                    open_path(APP_WEBSITE);
                }
            }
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
        if self.dry_run || self.clean_rx.is_some() {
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
        if self.dry_run || self.update_rx.is_some() {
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
        if self.dry_run {
            return;
        }
        let enable = self.settings.load_on_startup;
        let via_task = self.settings.skip_uac_warning;

        if let Err(error) = autostart::set_enabled(enable, via_task) {
            let title = self.lang.t("IDS_AUTOSTART_FAILED");
            self.show_message(title, error);
        }
    }

    pub fn apply_skip_uac(&mut self, cx: &mut Context<Self>) {
        if self.dry_run {
            return;
        }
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
        if self.dry_run {
            return;
        }
        self.save_config(cx);
        self.exiting = true;
        cx.quit();
    }

    pub fn open_website(&mut self) {
        if !self.dry_run {
            open_path(APP_WEBSITE);
        }
    }

    pub fn open_url(&mut self, url: &str) {
        if !self.dry_run {
            open_path(url);
        }
    }

    pub fn open_config_folder(&mut self) {
        if self.dry_run {
            return;
        }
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

/// Hand a target to the shell.
///
/// `ShellExecuteW` pumps the message loop while it works, and GPUI handles
/// window messages synchronously on the thread that called it: a message
/// delivered during that pump re-enters the window procedure while the click
/// handler is still running, and a panic there ends the process. The call
/// therefore runs on a thread of its own, which has its own message queue and
/// its own COM apartment, instead of borrowing the one the window lives in.
pub fn open_path(target: &str) {
    let target = target.to_string();
    thread::spawn(move || {
        let verb = to_wide("open");
        let file = to_wide(&target);
        // SAFETY: every pointer refers to a NUL-terminated buffer that
        // outlives the call, and the shell owns the result. The apartment is
        // this thread's own and is torn down before the thread ends; a
        // non-negative result means it was initialized and must be undone.
        unsafe {
            let com = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
            if com >= 0 {
                CoUninitialize();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext, InputPreference, Keystroke, KeystrokeEvent, Modifiers, TestAppContext};
    use memreduct_core::native::cleaner::StepResult;

    /// A view that reads and writes a throwaway configuration file and never
    /// reaches outside the process.
    fn view(cx: &mut TestAppContext, name: &str, settings: Settings) -> gpui::Entity<AppView> {
        let path = std::env::temp_dir().join(format!(
            "memreduct-app-{}-{name}.ini",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let config = Config::load_from(path, false);
        cx.new(|cx| AppView::new_for_test(config, settings, cx))
    }

    fn plain(cx: &mut TestAppContext, name: &str) -> gpui::Entity<AppView> {
        view(cx, name, Settings::default())
    }

    fn key_event(key: &str, modifiers: Modifiers) -> KeystrokeEvent {
        KeystrokeEvent {
            keystroke: Keystroke {
                modifiers,
                key: key.to_string(),
                key_char: None,
            },
            input_preference: InputPreference::KeyBindings,
            action: None,
            context_stack: Vec::new(),
        }
    }

    fn outcome(freed: u64) -> CleanOutcome {
        CleanOutcome {
            mask: cleaner::MASK_DEFAULT,
            before: freed + 100,
            after: 100,
            freed,
            steps: vec![StepResult {
                region: cleaner::WORKING_SET,
                status: Ok(()),
            }],
        }
    }

    // ------------------------------------------------------------- start-up

    #[gpui::test]
    fn a_new_view_starts_on_the_overview_without_a_dialog(cx: &mut TestAppContext) {
        let view = plain(cx, "start");
        view.update(cx, |this, _cx| {
            assert_eq!(this.page, Page::Overview);
            assert!(this.dialog.is_none());
            assert!(this.dry_run);
            assert!(!this.cleaning);
            assert!(!this.exiting);
            assert!(this.main_visible, "the window starts visible");
            assert!(!this.history.is_empty(), "the graph has a first sample");
            assert!(!this.limits.is_empty() && !this.intervals.is_empty());
            assert!(this.update_rx.is_none() && this.clean_rx.is_none());
        });
    }

    // ---------------------------------------------------------- pure helpers

    #[test]
    fn the_threshold_menu_lists_multiples_of_ten_around_the_value() {
        let values = generate_values(90, 99);
        assert!(values.contains(&90), "{values:?}");
        assert!(values.contains(&10), "{values:?}");
        assert!(values.iter().all(|v| *v > 0 && *v <= 99));
        assert!(
            values.windows(2).all(|w| w[0] < w[1]),
            "sorted without repeats: {values:?}"
        );
        assert!(values.len() <= MAX_SUBMENU_ITEMS as usize);
    }

    #[test]
    fn an_out_of_range_threshold_still_yields_a_usable_menu() {
        for (value, max) in [(0, 99), (1, 99), (5000, 1440), (99, 99)] {
            let values = generate_values(value, max);
            assert!(!values.is_empty(), "{value} of {max}");
            assert!(values.iter().all(|v| *v > 0 && *v <= max), "{values:?}");
        }
    }

    #[test]
    fn only_known_keys_can_be_captured() {
        assert_eq!(key_to_vk("f1"), Some(0x70));
        assert_eq!(key_to_vk("f24"), Some(0x87));
        assert_eq!(key_to_vk("space"), Some(0x20));
        assert_eq!(key_to_vk("enter"), Some(0x0D));
        assert_eq!(key_to_vk("a"), Some(0x41));
        assert_eq!(key_to_vk("A"), Some(0x41));
        assert_eq!(key_to_vk("5"), Some(0x35));
        assert_eq!(key_to_vk("f25"), None);
        assert_eq!(key_to_vk("ab"), None);
        assert_eq!(key_to_vk(""), None);
        assert_eq!(key_to_vk("中"), None);
    }

    #[test]
    fn automatic_cleaning_skips_the_freezing_regions_unless_allowed() {
        let mut settings = Settings::default();
        settings.reduct_mask = cleaner::MASK_ALL;
        settings.allow_standby_list_cleanup = false;

        let auto = AppView::effective_mask(&settings, CleanSource::Auto);
        assert_eq!(auto & cleaner::MASK_FREEZES, 0);
        assert_eq!(auto, cleaner::MASK_ALL & !cleaner::MASK_FREEZES);
        assert_eq!(
            AppView::effective_mask(&settings, CleanSource::Manual),
            cleaner::MASK_ALL,
            "a manual clean keeps every selected region"
        );

        settings.allow_standby_list_cleanup = true;
        assert_eq!(
            AppView::effective_mask(&settings, CleanSource::Auto),
            cleaner::MASK_ALL
        );
    }

    // ------------------------------------------------------------- keystrokes

    #[gpui::test]
    fn f1_opens_the_about_box_and_f2_the_general_page(cx: &mut TestAppContext) {
        let view = plain(cx, "keys");
        view.update(cx, |this, cx| {
            this.on_keystroke(&key_event("f1", Modifiers::none()), cx);
            assert_eq!(this.dialog, Some(Dialog::About));
            this.on_keystroke(&key_event("f2", Modifiers::none()), cx);
            assert_eq!(this.page, Page::General);
        });
    }

    #[gpui::test]
    fn a_modified_key_and_an_unknown_key_are_not_shortcuts(cx: &mut TestAppContext) {
        let view = plain(cx, "keys-modified");
        view.update(cx, |this, cx| {
            for modifiers in [
                Modifiers {
                    control: true,
                    ..Modifiers::none()
                },
                Modifiers {
                    alt: true,
                    ..Modifiers::none()
                },
                Modifiers {
                    shift: true,
                    ..Modifiers::none()
                },
            ] {
                this.on_keystroke(&key_event("f1", modifiers), cx);
                assert!(this.dialog.is_none(), "{modifiers:?} must not open anything");
            }
            this.on_keystroke(&key_event("x", Modifiers::none()), cx);
            assert!(this.dialog.is_none());
            assert_eq!(this.page, Page::Overview);
        });
    }

    #[gpui::test]
    fn capturing_a_hotkey_stores_the_combination(cx: &mut TestAppContext) {
        let view = plain(cx, "capture");
        view.update(cx, |this, cx| {
            this.hotkey_capture = true;
            this.on_keystroke(
                &key_event(
                    "f5",
                    Modifiers {
                        control: true,
                        alt: true,
                        ..Modifiers::none()
                    },
                ),
                cx,
            );
            assert!(!this.hotkey_capture);
            assert_eq!(
                this.settings.hotkey_clean,
                hotkey::encode_hotkey(false, true, true, 0x74)
            );
            assert_eq!(hotkey::format_hotkey(this.settings.hotkey_clean), "Ctrl+Alt+F5");
        });
    }

    #[gpui::test]
    fn escape_leaves_the_capture_and_an_unsupported_key_keeps_it_open(
        cx: &mut TestAppContext,
    ) {
        let view = plain(cx, "capture-escape");
        view.update(cx, |this, cx| {
            let before = this.settings.hotkey_clean;

            this.hotkey_capture = true;
            this.on_keystroke(&key_event("escape", Modifiers::none()), cx);
            assert!(!this.hotkey_capture);
            assert_eq!(this.settings.hotkey_clean, before);

            this.hotkey_capture = true;
            this.on_keystroke(&key_event("中", Modifiers::none()), cx);
            assert!(this.hotkey_capture, "an unsupported key keeps waiting");
            assert_eq!(this.settings.hotkey_clean, before);
        });
    }

    // ------------------------------------------------------------------ tray

    #[gpui::test]
    fn the_tray_menu_offers_every_region_and_both_thresholds(cx: &mut TestAppContext) {
        let view = plain(cx, "tray-menu");
        view.update(cx, |this, _cx| {
            this.elevated = true;
            this.os_version = (10, 0, 22631);
            let (entries, limits, intervals) = build_tray_menu(this);

            let submenus: Vec<&Vec<MenuEntry>> = entries
                .iter()
                .filter_map(|entry| match entry {
                    MenuEntry::Submenu { items, .. } => Some(items),
                    _ => None,
                })
                .collect();
            assert_eq!(submenus.len(), 3, "regions, threshold and interval");
            assert_eq!(submenus[0].len(), cleaner::REGIONS.len());
            assert_eq!(submenus[1].len(), limits.len() + 1, "plus the disable entry");
            assert_eq!(submenus[2].len(), intervals.len() + 1);

            for (index, (bit, _)) in cleaner::REGIONS.iter().enumerate() {
                match &submenus[0][index] {
                    MenuEntry::Item {
                        id, checked, enabled, ..
                    } => {
                        assert_eq!(*id, tray::CMD_REGION_BASE + bit);
                        assert_eq!(*checked, this.settings.reduct_mask & bit != 0);
                        assert!(*enabled, "an administrator on Windows 10 may clean it");
                    }
                    other => panic!("region entry {index} is {other:?}"),
                }
            }
        });
    }

    #[gpui::test]
    fn regions_the_system_cannot_clean_are_greyed_out(cx: &mut TestAppContext) {
        let view = plain(cx, "tray-menu-old");
        view.update(cx, |this, _cx| {
            this.elevated = false;
            let (entries, _, _) = build_tray_menu(this);
            let regions = entries
                .iter()
                .find_map(|entry| match entry {
                    MenuEntry::Submenu { items, .. } => Some(items),
                    _ => None,
                })
                .expect("the region submenu is there");
            for entry in regions {
                match entry {
                    MenuEntry::Item { enabled, .. } => {
                        assert!(!enabled, "a standard user cannot clean anything")
                    }
                    other => panic!("unexpected entry {other:?}"),
                }
            }
        });
    }

    #[gpui::test]
    fn the_tray_menu_toggles_a_region(cx: &mut TestAppContext) {
        let view = plain(cx, "tray-region");
        view.update(cx, |this, cx| {
            let bit = cleaner::STANDBY_LIST;
            assert_eq!(this.settings.reduct_mask & bit, 0);
            this.on_tray_menu(tray::CMD_REGION_BASE + bit, cx);
            assert_eq!(this.settings.reduct_mask & bit, bit);
            this.on_tray_menu(tray::CMD_REGION_BASE + bit, cx);
            assert_eq!(this.settings.reduct_mask & bit, 0);
        });
    }

    #[gpui::test]
    fn the_tray_menu_sets_the_thresholds(cx: &mut TestAppContext) {
        let view = plain(cx, "tray-thresholds");
        view.update(cx, |this, cx| {
            this.settings.autoreduct_enable = true;
            this.settings.autoreduct_interval_enable = true;

            this.on_tray_menu(CMD_LIMIT_DISABLE, cx);
            assert!(!this.settings.autoreduct_enable);
            this.on_tray_menu(CMD_INTERVAL_DISABLE, cx);
            assert!(!this.settings.autoreduct_interval_enable);

            let limits = this.limits.clone();
            let intervals = this.intervals.clone();
            assert!(!limits.is_empty() && !intervals.is_empty());

            this.on_tray_menu(CMD_LIMIT_BASE, cx);
            assert!(this.settings.autoreduct_enable);
            assert_eq!(this.settings.autoreduct_value, limits[0]);

            this.on_tray_menu(CMD_INTERVAL_BASE, cx);
            assert!(this.settings.autoreduct_interval_enable);
            assert_eq!(this.settings.autoreduct_interval_value, intervals[0]);
        });
    }

    #[gpui::test]
    fn an_unknown_tray_command_changes_nothing(cx: &mut TestAppContext) {
        let view = plain(cx, "tray-unknown");
        view.update(cx, |this, cx| {
            let before = this.settings.clone();
            let page = this.page;
            this.on_tray_menu(9999, cx);
            assert_eq!(this.settings, before);
            assert_eq!(this.page, page);
            assert!(this.dialog.is_none());
        });
    }

    #[gpui::test]
    fn the_tray_menu_opens_the_settings_and_the_about_box(cx: &mut TestAppContext) {
        let view = plain(cx, "tray-open");
        view.update(cx, |this, cx| {
            this.set_main_visible(false);

            this.on_tray_menu(tray::CMD_SETTINGS, cx);
            assert_eq!(this.page, Page::General);
            assert!(this.main_visible);

            this.on_tray_menu(tray::CMD_ABOUT, cx);
            assert_eq!(this.dialog, Some(Dialog::About));
            assert!(this.main_visible);

            this.on_tray_menu(tray::CMD_SHOW, cx);
            assert!(!this.main_visible, "show/hide toggles the window");
        });
    }

    #[gpui::test]
    fn cleaning_from_the_tray_asks_first(cx: &mut TestAppContext) {
        let view = plain(cx, "tray-clean");
        view.update(cx, |this, cx| {
            this.on_tray_menu(tray::CMD_CLEAN, cx);
            assert!(matches!(this.dialog, Some(Dialog::ConfirmClean { .. })));
            assert!(!this.cleaning);
        });
    }

    #[gpui::test]
    fn the_tray_commands_that_leave_the_process_do_nothing_in_a_dry_run(
        cx: &mut TestAppContext,
    ) {
        let view = plain(cx, "tray-dry");
        view.update(cx, |this, cx| {
            let before = this.settings.clone();
            this.on_tray_menu(tray::CMD_WEBSITE, cx);
            this.on_tray_menu(tray::CMD_EXIT, cx);
            assert!(!this.exiting, "a dry run must not quit the test process");
            assert_eq!(this.settings, before);
            assert!(this.dialog.is_none());
        });
    }

    #[gpui::test]
    fn a_double_click_only_acts_once(cx: &mut TestAppContext) {
        let view = plain(cx, "tray-double");
        view.update(cx, |this, cx| {
            this.settings.tray_action_dc = 0;
            let before = this.main_visible;
            this.on_tray_event(TrayEvent::LeftClick, cx);
            assert_eq!(this.main_visible, !before);
            this.on_tray_event(TrayEvent::LeftDoubleClick, cx);
            assert_eq!(
                this.main_visible,
                !before,
                "the second half of a double click is ignored"
            );
        });
    }

    #[gpui::test]
    fn the_tray_click_actions_follow_the_settings(cx: &mut TestAppContext) {
        let view = plain(cx, "tray-actions");
        view.update(cx, |this, cx| {
            this.settings.tray_action_dc = 1;
            this.tray_action(TrayAction::Single, cx);
            assert!(matches!(this.dialog, Some(Dialog::ConfirmClean { .. })));

            this.dialog = None;
            this.settings.tray_action_mc = 2;
            this.tray_action(TrayAction::Middle, cx);
            assert!(this.dialog.is_none(), "opening the task manager is a no-op here");

            this.settings.tray_action_mc = 0;
            let before = this.main_visible;
            this.tray_action(TrayAction::Middle, cx);
            assert_eq!(this.main_visible, !before);
        });
    }

    // -------------------------------------------------------------- cleaning

    #[gpui::test]
    fn a_manual_clean_asks_and_lists_the_selected_regions(cx: &mut TestAppContext) {
        let view = plain(cx, "clean-confirm");
        view.update(cx, |this, cx| {
            this.request_clean(CleanSource::Manual, cx);
            let Some(Dialog::ConfirmClean { regions }) = &this.dialog else {
                panic!("the confirmation is missing");
            };
            for (bit, _) in cleaner::REGIONS {
                let line = format!("- {}", region_name(this, bit));
                let listed = regions.lines().any(|entry| entry == line);
                assert_eq!(
                    listed,
                    this.settings.reduct_mask & bit != 0,
                    "region {bit:#04x} in {regions:?}"
                );
            }
            assert!(!this.cleaning);
        });
    }

    #[gpui::test]
    fn accepting_the_confirmation_starts_nothing_in_a_dry_run(cx: &mut TestAppContext) {
        let view = plain(cx, "clean-accept");
        view.update(cx, |this, cx| {
            this.request_clean(CleanSource::Manual, cx);
            this.dont_ask = true;
            this.confirm_clean(cx);

            assert!(this.dialog.is_none());
            assert!(
                !this.settings.show_reduct_confirmation,
                "do not ask again is remembered"
            );
            assert!(!this.dont_ask, "the flag is consumed");
            assert!(!this.cleaning);
            assert!(this.clean_rx.is_none(), "no cleaning thread is started");
        });
    }

    #[gpui::test]
    fn an_automatic_clean_never_asks(cx: &mut TestAppContext) {
        let view = plain(cx, "clean-auto");
        view.update(cx, |this, cx| {
            this.request_clean(CleanSource::Auto, cx);
            assert!(this.dialog.is_none());
            assert!(!this.cleaning);
        });
    }

    #[gpui::test]
    fn an_open_dialog_is_not_replaced_by_a_clean_request(cx: &mut TestAppContext) {
        let view = plain(cx, "clean-busy");
        view.update(cx, |this, cx| {
            this.dialog = Some(Dialog::About);
            this.request_clean(CleanSource::Manual, cx);
            assert_eq!(this.dialog, Some(Dialog::About));
        });
    }

    #[gpui::test]
    fn the_global_hotkey_cleans_without_asking(cx: &mut TestAppContext) {
        let view = plain(cx, "clean-hotkey");
        view.update(cx, |this, cx| {
            this.on_event(Event::Hotkey(HOTKEY_ID_CLEAN), cx);
            assert!(
                this.dialog.is_none(),
                "the hotkey is documented as cleaning straight away"
            );
            assert!(!this.cleaning, "a dry run starts nothing");

            this.on_event(Event::Hotkey(999), cx);
            assert!(this.dialog.is_none());
        });
    }

    #[gpui::test]
    fn a_finished_clean_reports_the_freed_memory(cx: &mut TestAppContext) {
        let view = plain(cx, "clean-finished");
        view.update(cx, |this, cx| {
            this.settings.log_clean_results = false;
            this.settings.balloon_clean_results = false;
            this.cleaning = true;
            this.finish_clean(outcome(600), cx);

            assert!(!this.cleaning);
            assert!(this.last_clean.contains(&util::format_bytes(600)));
            assert!(this.settings.statistic_last_reduct > 0);
        });
    }

    #[gpui::test]
    fn a_finished_job_is_picked_up_by_the_next_tick(cx: &mut TestAppContext) {
        let view = plain(cx, "clean-poll");
        view.update(cx, |this, cx| {
            this.settings.log_clean_results = false;
            this.settings.balloon_clean_results = false;
            let (tx, rx) = channel();
            tx.send(outcome(1024)).expect("the outcome is queued");
            this.clean_rx = Some(rx);
            this.cleaning = true;

            this.poll_jobs(cx);
            assert!(this.clean_rx.is_none());
            assert!(!this.cleaning);
            assert!(this.last_clean.contains(&util::format_bytes(1024)));
        });
    }

    // --------------------------------------------------------------- updates

    #[gpui::test]
    fn a_newer_release_opens_the_download_dialog(cx: &mut TestAppContext) {
        let view = plain(cx, "update-new");
        view.update(cx, |this, cx| {
            let release = update::Release {
                tag: "v9.9.9".to_string(),
                version: "9.9.9".to_string(),
                asset: Some("memreduct-9.9.9-win64-setup.exe".to_string()),
                via: None,
            };
            this.finish_update(Ok(release), cx);

            let Some(Dialog::Update { text, url, .. }) = &this.dialog else {
                panic!("the update dialog is missing");
            };
            assert!(text.contains("9.9.9"), "{text}");
            assert!(url.contains("v9.9.9"), "{url}");
            assert_eq!(this.update_status, *text);
        });
    }

    #[gpui::test]
    fn the_same_version_reports_that_there_is_nothing_new(cx: &mut TestAppContext) {
        let view = plain(cx, "update-same");
        view.update(cx, |this, cx| {
            let release = update::Release {
                tag: format!("v{}", memreduct_core::APP_VERSION),
                version: memreduct_core::APP_VERSION.to_string(),
                asset: None,
                via: None,
            };
            this.finish_update(Ok(release), cx);

            assert!(matches!(this.dialog, Some(Dialog::Message { .. })));
            assert_eq!(this.update_status, this.lang.t("IDS_UPDATE_NONE"));
        });
    }

    #[gpui::test]
    fn a_failed_check_reports_the_error(cx: &mut TestAppContext) {
        let view = plain(cx, "update-error");
        view.update(cx, |this, cx| {
            this.finish_update(Err("boom".to_string()), cx);
            assert!(matches!(this.dialog, Some(Dialog::Message { .. })));
            assert_eq!(this.update_status, this.lang.t("IDS_UPDATE_ERROR"));
        });
    }

    #[gpui::test]
    fn a_dry_run_never_asks_the_update_server(cx: &mut TestAppContext) {
        let view = plain(cx, "update-dry");
        view.update(cx, |this, _cx| {
            this.start_update_check();
            assert!(this.update_rx.is_none());
            assert!(this.update_status.is_empty());
        });
    }

    // -------------------------------------------------------------- settings

    #[gpui::test]
    fn saving_writes_the_configuration_file(cx: &mut TestAppContext) {
        let view = plain(cx, "save");
        view.update(cx, |this, cx| {
            this.settings.always_on_top = true;
            this.save_config(cx);

            let text = std::fs::read_to_string(&this.config.path).expect("the file is written");
            assert!(text.contains("AlwaysOnTop=1"), "{text}");
            assert!(this.dialog.is_none(), "a successful save reports nothing");
        });
    }

    #[gpui::test]
    fn switching_the_language_changes_the_text(cx: &mut TestAppContext) {
        let view = plain(cx, "language");
        view.update(cx, |this, _cx| {
            assert_eq!(this.lang.name, "English");

            this.settings.language = "简体中文".to_string();
            this.apply_language();
            assert_eq!(this.lang.name, "简体中文");
            assert_eq!(this.lang.t("IDS_CLEAN"), "清理内存");

            this.settings.language = "no such language".to_string();
            this.apply_language();
            assert_eq!(this.lang.name, "English", "an unknown language falls back");
        });
    }

    #[gpui::test]
    fn resetting_restores_every_default(cx: &mut TestAppContext) {
        let view = plain(cx, "reset");
        view.update(cx, |this, cx| {
            this.settings.always_on_top = true;
            this.settings.reduct_mask = 0;
            this.settings.ui_scale = 1.5;
            this.settings.language = "简体中文".to_string();
            this.settings.update_route = update::UpdateRoute::Proxy;

            this.reset_settings(cx);

            assert_eq!(this.settings, Settings::default());
            assert_eq!(this.lang.name, "English");
            assert_eq!(this.page, Page::Overview, "the page is not part of the reset");
        });
    }

    #[gpui::test]
    fn a_dry_run_never_touches_the_system(cx: &mut TestAppContext) {
        let view = plain(cx, "dry-run");
        view.update(cx, |this, cx| {
            this.settings.load_on_startup = true;
            this.apply_autostart();
            this.settings.skip_uac_warning = true;
            this.apply_skip_uac(cx);
            this.start_update_check();
            this.open_website();
            this.open_url("https://example.invalid/");
            this.open_config_folder();
            this.exit(cx);

            assert!(
                this.settings.skip_uac_warning,
                "a failed scheduled task would have reverted it"
            );
            assert!(this.update_rx.is_none());
            assert!(!this.exiting);
            assert!(this.dialog.is_none());
        });
    }

    // --------------------------------------------------------------- windows

    #[gpui::test]
    fn closing_the_window_hides_it_and_exiting_is_ignored_in_a_dry_run(
        cx: &mut TestAppContext,
    ) {
        let view = plain(cx, "window");
        view.update(cx, |this, cx| {
            assert!(this.main_visible);
            this.on_close_requested();
            assert!(!this.main_visible, "closing hides to the tray");

            this.toggle_main();
            assert!(this.main_visible);

            this.exit(cx);
            assert!(!this.exiting);
        });
    }

    // ---------------------------------------------------------- region names

    #[gpui::test]
    fn the_freezing_regions_are_marked(cx: &mut TestAppContext) {
        let view = plain(cx, "region-names");
        view.update(cx, |this, _cx| {
            assert!(region_name(this, cleaner::STANDBY_LIST).ends_with('*'));
            assert!(region_name(this, cleaner::MODIFIED_LIST).ends_with('*'));
            assert!(!region_name(this, cleaner::WORKING_SET).ends_with('*'));
            assert!(region_name(this, cleaner::REGISTRY_CACHE).contains("win8.1+"));
            assert!(
                region_name(this, cleaner::COMBINE_MEMORY_LISTS).contains("win10+")
            );
            assert!(region_list_text(this, 0).is_empty());
        });
    }

    #[gpui::test]
    fn regions_the_system_cannot_clean_are_disabled(cx: &mut TestAppContext) {
        let view = plain(cx, "region-enabled");
        view.update(cx, |this, _cx| {
            this.elevated = false;
            for (bit, _) in cleaner::REGIONS {
                assert!(!region_enabled(this, bit), "nothing works without privileges");
            }

            this.elevated = true;
            this.os_version = (6, 1, 7601);
            assert!(!region_enabled(this, cleaner::REGISTRY_CACHE));
            assert!(!region_enabled(this, cleaner::COMBINE_MEMORY_LISTS));
            assert!(region_enabled(this, cleaner::WORKING_SET));

            this.os_version = (10, 0, 22631);
            for (bit, _) in cleaner::REGIONS {
                assert!(region_enabled(this, bit), "region {bit:#04x}");
            }
        });
    }

    // ------------------------------------------------------------- stability

    #[gpui::test]
    fn ticking_keeps_the_history_bounded(cx: &mut TestAppContext) {
        let view = plain(cx, "tick");
        view.update(cx, |this, cx| {
            for _ in 0..(crate::graph::SLOTS * 2) {
                this.tick(cx);
            }
            assert!(!this.history.is_empty());
            assert!(
                this.history.len() <= crate::graph::SLOTS,
                "the graph kept {} samples",
                this.history.len()
            );
            assert!(this.dialog.is_none(), "ticking opens nothing on its own");
        });
    }
}
