//! Mem Reduct (Rust rewrite): the GUI executable.
//!
//! The switches understood by the original (-clean, -clean:full) are
//! forwarded to the shared command-line interface; everything else starts the
//! window and the tray icon.

#![windows_subsystem = "windows"]

mod app;
mod dialogs;
mod graph;
mod pages;
mod theme;
mod widgets;
mod win;

use std::io::Write;
use std::path::PathBuf;

use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use memreduct_core::config::Config;
use memreduct_core::settings::Settings;
use memreduct_core::util::to_wide;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Threading::CreateMutexW;

/// The Windows backend, wired up by hand: `gpui_platform` would pull in
/// gpui's own application manifest, which cannot coexist with ours.
fn application() -> gpui::Application {
    gpui::Application::with_platform(std::rc::Rc::new(
        gpui_platform_windows::WindowsPlatform::new(false)
            .expect("failed to initialize Windows platform"),
    ))
}

/// A panic inside a window message handler ends the process, and the Windows
/// subsystem binary has no console to print it to. Write the panic to a file
/// next to the configuration instead, so a crash can be read afterwards.
fn install_panic_log() {
    let config = Config::load();
    let mut path = config
        .path
        .parent()
        .map(|dir| dir.join("memreduct-crash.log"))
        .unwrap_or_else(|| PathBuf::from("memreduct-crash.log"));
    if let Some(dir) = path.parent() {
        if std::fs::create_dir_all(dir).is_err() {
            path = std::env::temp_dir().join("memreduct-crash.log");
        }
    }
    install_panic_log_at(path);
}

fn install_panic_log_at(path: PathBuf) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = writeln!(file, "{} {info}", memreduct_core::util::now_unix());
        }
        previous(info);
    }));
}

fn main() {
    install_panic_log();

    let args: Vec<String> = std::env::args().collect();
    if memreduct_core::cli::wants_cli(&args) {
        // The Windows subsystem starts without a console, and the forwarded
        // command prints its result.
        memreduct_core::console::attach_console();
        std::process::exit(memreduct_core::cli::run(args));
    }

    // Nothing may print once the window runs: without a console the standard
    // handles are invalid and printing would panic.
    memreduct_core::console::discard_output();

    if !single_instance() {
        return;
    }

    let start_minimized = Settings::load(&Config::load()).start_minimized;

    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(
            None,
            size(px(app::WINDOW_SIZE.0), px(app::WINDOW_SIZE.1)),
            cx,
        );
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            // Without a titlebar the Windows platform falls back to a
            // borderless window that cannot be moved.
            titlebar: Some(TitlebarOptions {
                title: Some(memreduct_core::APP_NAME.into()),
                appears_transparent: false,
                traffic_light_position: None,
            }),
            // The window always starts hidden and is placed by hand: GPUI only
            // honours the bounds above for a window that starts visible.
            show: false,
            focus: false,
            window_min_size: Some(size(px(680.0), px(480.0))),
            ..Default::default()
        };

        cx.spawn(async move |cx| {
            let opened = cx
                .open_window(options, |window, cx| {
                    let hwnd = win::hwnd(window);
                    let config = Config::load();
                    let settings = Settings::load(&config);
                    let view = cx.new(|cx| app::AppView::new(config, settings, hwnd, cx));

                    // Closing the window hides it to the tray, like the original.
                    window.on_window_should_close(cx, {
                        let view = view.clone();
                        move |_window, cx| {
                            view.update(cx, |this, _cx| this.on_close_requested());
                            false
                        }
                    });

                    view
                })
                .await;

            if let Ok(handle) = opened {
                if !start_minimized {
                    let _ = handle.update(cx, |view, _window, _cx| view.set_main_visible(true));
                }
            }
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_written_to_the_crash_log() {
        let path = std::env::temp_dir().join(format!(
            "memreduct-crash-{}.log",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);

        let original = std::panic::take_hook();
        install_panic_log_at(path.clone());
        let _ = std::panic::catch_unwind(|| panic!("the window procedure exploded"));
        std::panic::set_hook(original);

        let text = std::fs::read_to_string(&path).expect("the crash log is written");
        assert!(text.contains("the window procedure exploded"), "{text}");
        let _ = std::fs::remove_file(&path);
    }
}

/// Only one instance may own the tray icon.
fn single_instance() -> bool {
    // Session-local name: creating objects in the Global namespace needs a
    // privilege that standard users do not hold, which would silently disable
    // the check.
    let name = to_wide("MemReductRustSingleInstance");
    // SAFETY: the mutex is intentionally never released; the process owns it
    // until it exits.
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if handle.is_null() {
            return true;
        }
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}
