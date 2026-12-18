//! The window body: a sidebar of pages and the page currently selected.

use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, MouseButton, SharedString, div, px};
use memreduct_core::hotkey::format_hotkey;
use memreduct_core::native::{MemoryRegion, cleaner, tweaks};
use memreduct_core::native::cleaner::CleanSource;
use memreduct_core::settings;
use memreduct_core::update::{self, UpdateChannel, UpdateRoute};
use memreduct_core::util::format_bytes;
use memreduct_core::{APP_NAME, APP_VERSION};

use crate::app::{AppView, Dialog, Page, region_enabled, region_name};
use crate::graph;
use crate::widgets::{self, u};

const PAGES: [(Page, &str); 6] = [
    (Page::Overview, "IDS_OVERVIEW"),
    (Page::General, "IDS_SETTINGS_GENERAL"),
    (Page::Memory, "IDS_SETTINGS_MEMORY"),
    (Page::Appearance, "IDS_SETTINGS_APPEARANCE"),
    (Page::Tray, "IDS_SETTINGS_TRAY"),
    (Page::Advanced, "IDS_TITLE_ADVANCED"),
];

pub fn render(view: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    let theme = view.theme;
    div()
        .relative()
        .flex()
        .size_full()
        .bg(theme.window_bg)
        .text_color(theme.text)
        .child(sidebar(view, cx))
        .child(content(view, cx))
        .child(crate::dialogs::overlay(view, cx))
}

// ------------------------------------------------------------------- sidebar

fn sidebar(view: &AppView, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;

    let mut column = div()
        .w(u(172.0))
        .flex()
        .flex_col()
        .gap(u(2.0))
        .p(u(10.0))
        .bg(theme.sidebar_bg)
        .border_r_1()
        .border_color(theme.divider);

    column = column.child(
        div()
            .px(u(10.0))
            .py(u(8.0))
            .text_size(u(15.0))
            .font_weight(FontWeight::SEMIBOLD)
            .child(APP_NAME),
    );

    for (page, key) in PAGES {
        column = column.child(nav_item(view, page, key, cx));
    }

    column = column.child(div().flex_1());
    column = column.child(
        div()
            .px(u(10.0))
            .py(u(6.0))
            .text_size(u(11.0))
            .text_color(theme.text_muted)
            .child(format!("v{APP_VERSION}")),
    );

    column
}

fn nav_item(view: &AppView, page: Page, key: &str, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;
    let selected = view.page == page;
    let label = view.lang.t(key);

    div()
        .flex()
        .items_center()
        .gap(u(8.0))
        .px(u(10.0))
        .py(u(6.0))
        .rounded(u(6.0))
        .bg(if selected {
            theme.accent
        } else {
            theme.sidebar_bg
        })
        .text_color(if selected {
            theme.accent_text
        } else {
            theme.text
        })
        .text_size(u(13.0))
        .cursor_pointer()
        .hover(move |style| {
            if selected {
                style
            } else {
                style.bg(theme.track)
            }
        })
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _event, _window, cx| {
            this.page = page;
            this.open_select = None;
            this.open_color = None;
            this.hotkey_capture = false;
            cx.notify();
        }))
        .child(label)
}

// ------------------------------------------------------------------- content

fn content(view: &AppView, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;
    let title = view
        .lang
        .t(PAGES.iter().find(|(page, _)| *page == view.page).map(|(_, key)| *key).unwrap_or("IDS_OVERVIEW"));

    let body = match view.page {
        Page::Overview => overview(view),
        Page::General => general(view, cx),
        Page::Memory => memory(view, cx),
        Page::Appearance => appearance(view, cx),
        Page::Tray => tray(view, cx),
        Page::Advanced => advanced(view, cx),
    };

    let mut column = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .px(u(20.0))
                .py(u(14.0))
                .border_b_1()
                .border_color(theme.divider)
                .child(
                    div()
                        .text_size(u(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                ),
        );

    column = column.child(
        div()
            .id("page-scroll")
            .flex_1()
            .overflow_y_scroll()
            .p(u(20.0))
            .flex()
            .flex_col()
            .gap(u(14.0))
            .child(body),
    );

    if view.page == Page::Overview {
        column = column.child(action_bar(view, cx));
    }

    column
}

fn action_bar(view: &AppView, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;
    let label = if view.cleaning {
        view.lang.t("IDS_CLEANING")
    } else {
        view.lang.t("IDS_CLEAN")
    };

    div()
        .flex()
        .items_center()
        .gap(u(12.0))
        .px(u(20.0))
        .py(u(12.0))
        .border_t_1()
        .border_color(theme.divider)
        .bg(theme.sidebar_bg)
        .child(widgets::button(
            label,
            &theme,
            true,
            view.cleaning,
            cx.listener(|this, _event, _window, cx| {
                this.request_clean(CleanSource::Manual, cx);
                cx.notify();
            }),
        ))
        .child(
            div()
                .flex_1()
                .truncate()
                .text_size(u(12.0))
                .text_color(theme.text_muted)
                .child(view.last_clean.clone()),
        )
}

// ------------------------------------------------------------------ overview

fn overview(view: &AppView) -> Div {
    let theme = view.theme;
    let mut column = div().flex().flex_col().gap(u(14.0));

    let physical = view.lang.t("IDS_GROUP_1");
    column = column.child(memory_card(view, physical, &view.info.physical));

    let pagefile = view.lang.t("IDS_GROUP_2");
    column = column.child(memory_card(view, pagefile, &view.info.pagefile));

    let cache = view.lang.t("IDS_GROUP_3");
    column = column.child(memory_card(view, cache, &view.info.system_cache));

    if view.settings.show_memory_lists {
        column = column.child(lists_card(view));
    }

    if view.settings.show_graph {
        column = column.child(
            widgets::card(&theme)
                .child(widgets::section_title(
                    view.lang.t("IDS_GRAPH_TITLE"),
                    &theme,
                ))
                .child(graph::graph(view.history.clone(), &theme)),
        );
    }

    column
}

fn memory_card(view: &AppView, title: String, region: &MemoryRegion) -> Div {
    let theme = view.theme;
    let color = theme.usage(
        region.percent_f as f32,
        view.settings.tray_level_warning,
        view.settings.tray_level_danger,
    );

    widgets::card(&theme)
        .child(
            widgets::row()
                .child(
                    div()
                        .text_size(u(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(u(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color)
                        .child(format!("{:.1}%", region.percent_f)),
                ),
        )
        .child(widgets::progress((region.percent_f / 100.0) as f32, &theme, color))
        .child(stat_row(
            view,
            "IDS_ITEM_1",
            &format!(
                "{} / {}",
                format_bytes(region.used),
                format_bytes(region.total)
            ),
        ))
        .child(stat_row(view, "IDS_ITEM_2", &format_bytes(region.free)))
        .child(stat_row(view, "IDS_ITEM_3", &format_bytes(region.total)))
}

fn stat_row(view: &AppView, key: &str, value: &str) -> Div {
    let theme = view.theme;
    widgets::row()
        .child(
            div()
                .text_size(u(12.0))
                .text_color(theme.text_muted)
                .child(view.lang.t(key)),
        )
        .child(
            div()
                .text_size(u(12.0))
                .text_color(theme.text)
                .child(value.to_string()),
        )
}

fn lists_card(view: &AppView) -> Div {
    let theme = view.theme;
    let Some(lists) = &view.info.lists else {
        return div();
    };

    let rows = [
        ("IDS_LIST_ZEROED", lists.zeroed),
        ("IDS_LIST_FREE", lists.free),
        ("IDS_LIST_MODIFIED", lists.modified),
        ("IDS_LIST_STANDBY", lists.standby),
        ("IDS_LIST_STANDBY_LOW", lists.standby_low_priority),
    ];

    let mut card = widgets::card(&theme)
        .child(widgets::section_title(view.lang.t("IDS_MEMORY_LISTS"), &theme));
    for (key, value) in rows {
        card = card.child(stat_row(view, key, &format_bytes(value)));
    }
    card
}

// ------------------------------------------------------------------ helpers

fn toggle(
    view: &AppView,
    cx: &mut Context<AppView>,
    key: &str,
    value: bool,
    disabled: bool,
    apply: impl Fn(&mut AppView, bool, &mut Context<AppView>) + 'static,
) -> Div {
    let theme = view.theme;
    widgets::checkbox(
        view.lang.t(key),
        value,
        &theme,
        disabled,
        cx.listener(move |this, _event, _window, cx| {
            apply(this, !value, cx);
            cx.notify();
        }),
    )
}

fn slider_row(
    view: &AppView,
    cx: &mut Context<AppView>,
    label: String,
    value: f32,
    min: f32,
    max: f32,
    display: String,
    apply: impl Fn(&mut AppView, &f32, &mut Context<AppView>) + 'static,
) -> Div {
    let theme = view.theme;
    widgets::row()
        .child(
            div()
                .flex_1()
                .text_size(u(13.0))
                .text_color(theme.text)
                .child(label),
        )
        .child(
            div()
                .w(u(64.0))
                .text_size(u(13.0))
                .text_color(theme.text_muted)
                .child(display),
        )
        .child(
            div().w(u(190.0)).child(widgets::slider(
                value,
                min,
                max,
                &theme,
                cx.listener(move |this, value, _window, cx| {
                    apply(this, value, cx);
                    cx.notify();
                }),
            )),
        )
}

fn options(list: &[String]) -> Vec<SharedString> {
    list.iter()
        .map(|name| SharedString::from(name.clone()))
        .collect()
}

fn flip(current: Option<&'static str>, key: &'static str) -> Option<&'static str> {
    if current == Some(key) {
        None
    } else {
        Some(key)
    }
}

// ------------------------------------------------------------------- general

fn general(view: &AppView, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;
    let mut column = div().flex().flex_col().gap(u(14.0));

    column = column.child(
        widgets::card(&theme)
            .child(widgets::section_title(view.lang.t("IDS_TITLE_1"), &theme))
            .child(toggle(
                view,
                cx,
                "IDS_ALWAYSONTOP_CHK",
                view.settings.always_on_top,
                false,
                |this, value, cx| {
                    this.settings.always_on_top = value;
                    this.apply_always_on_top();
                    this.save_config(cx);
                },
            ))
            .child(toggle(
                view,
                cx,
                "IDS_LOADONSTARTUP_CHK",
                view.settings.load_on_startup,
                false,
                |this, value, cx| {
                    this.settings.load_on_startup = value;
                    this.apply_autostart();
                    this.save_config(cx);
                },
            ))
            .child(toggle(
                view,
                cx,
                "IDS_STARTMINIMIZED_CHK",
                view.settings.start_minimized,
                false,
                |this, value, cx| {
                    this.settings.start_minimized = value;
                    this.save_config(cx);
                },
            ))
            .child(toggle(
                view,
                cx,
                "IDS_REDUCTCONFIRMATION_CHK",
                view.settings.show_reduct_confirmation,
                false,
                |this, value, cx| {
                    this.settings.show_reduct_confirmation = value;
                    this.save_config(cx);
                },
            ))
            .child(toggle(
                view,
                cx,
                "IDS_SKIPUACWARNING_CHK",
                view.settings.skip_uac_warning,
                false,
                |this, value, cx| {
                    this.settings.skip_uac_warning = value;
                    this.apply_skip_uac(cx);
                    this.save_config(cx);
                },
            ))
            .child(toggle(
                view,
                cx,
                "IDS_CHECKUPDATES_CHK",
                view.settings.check_updates,
                false,
                |this, value, cx| {
                    this.settings.check_updates = value;
                    this.save_config(cx);
                },
            )),
    );

    column = column.child(
        widgets::card(&theme)
            .child(widgets::section_title(view.lang.t("IDS_TITLE_2"), &theme))
            .child(
                widgets::row()
                    .child(
                        div()
                            .flex_1()
                            .text_size(u(13.0))
                            .child(view.lang.t("IDS_LANGUAGE_HINT")),
                    )
                    .child(
                        div().w(u(190.0)).child(widgets::select(
                            "language",
                            view.settings.language.clone(),
                            options(&view.languages),
                            view.open_select == Some("language"),
                            &theme,
                            cx.listener(|this, _event, _window, cx| {
                                this.open_select = flip(this.open_select, "language");
                                cx.notify();
                            }),
                            cx.listener(|this, index: &usize, _window, cx| {
                                if let Some(name) = this.languages.get(*index).cloned() {
                                    this.settings.language = name;
                                }
                                this.open_select = None;
                                this.apply_language();
                                this.save_config(cx);
                                cx.notify();
                            }),
                        )),
                    ),
            ),
    );

    column = column.child(
        widgets::card(&theme)
            .child(widgets::section_title(view.lang.t("IDS_VIEW"), &theme))
            .child(toggle(
                view,
                cx,
                "IDS_SHOW_GRAPH_CHK",
                view.settings.show_graph,
                false,
                |this, value, cx| {
                    this.settings.show_graph = value;
                    this.save_config(cx);
                },
            ))
            .child(toggle(
                view,
                cx,
                "IDS_SHOW_MEMORY_LISTS_CHK",
                view.settings.show_memory_lists,
                false,
                |this, value, cx| {
                    this.settings.show_memory_lists = value;
                    this.save_config(cx);
                },
            ))
            .child(toggle(
                view,
                cx,
                "IDS_USEDARKTHEME",
                view.settings.use_dark_theme,
                false,
                |this, value, cx| {
                    this.settings.use_dark_theme = value;
                    this.apply_theme();
                    this.save_config(cx);
                },
            ))
            .child(slider_row(
                view,
                cx,
                view.lang.t("IDS_UI_SCALE"),
                view.settings.ui_scale,
                0.75,
                2.0,
                format!("{:.2}", view.settings.ui_scale),
                |this, value, cx| {
                    this.settings.ui_scale = (value * 100.0).round() / 100.0;
                    this.apply_theme();
                    this.save_config(cx);
                },
            )),
    );

    column
}

// -------------------------------------------------------------------- memory

fn memory(view: &AppView, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;
    let mut column = div().flex().flex_col().gap(u(14.0));

    let mut regions = widgets::card(&theme)
        .child(widgets::section_title(view.lang.t("IDS_TITLE_3"), &theme));
    for (bit, _) in cleaner::REGIONS {
        let name = region_name(view, bit);
        let enabled = region_enabled(view, bit);
        let on = view.settings.reduct_mask & bit != 0;
        regions = regions.child(widgets::checkbox(
            name,
            on,
            &theme,
            !enabled,
            cx.listener(move |this, _event, _window, cx| {
                let turn_on = this.settings.reduct_mask & bit == 0;
                let freezes = bit == cleaner::STANDBY_LIST || bit == cleaner::MODIFIED_LIST;
                if turn_on && freezes && !this.freeze_warned {
                    this.dialog = Some(Dialog::ConfirmFreeze { region: bit });
                } else {
                    if turn_on {
                        this.settings.reduct_mask |= bit;
                    } else {
                        this.settings.reduct_mask &= !bit;
                    }
                    this.save_config(cx);
                    this.rebuild_tray_menu();
                }
                cx.notify();
            }),
        ));
    }
    column = column.child(regions);

    column = column.child(
        widgets::card(&theme)
            .child(widgets::section_title(view.lang.t("IDS_TITLE_4"), &theme))
            .child(toggle(
                view,
                cx,
                "IDS_AUTOREDUCTENABLE_CHK",
                view.settings.autoreduct_enable,
                !view.elevated,
                |this, value, cx| {
                    this.settings.autoreduct_enable = value;
                    this.save_config(cx);
                    this.rebuild_tray_menu();
                },
            ))
            .child(slider_row(
                view,
                cx,
                view.lang.t("IDS_AUTOREDUCT_OFF"),
                view.settings.autoreduct_value as f32,
                0.0,
                100.0,
                format!("{}%", view.settings.autoreduct_value),
                |this, value, cx| {
                    this.settings.autoreduct_value = value.round() as u32;
                    this.save_config(cx);
                    this.rebuild_tray_menu();
                },
            ))
            .child(toggle(
                view,
                cx,
                "IDS_AUTOREDUCTINTERVALENABLE_CHK",
                view.settings.autoreduct_interval_enable,
                !view.elevated,
                |this, value, cx| {
                    this.settings.autoreduct_interval_enable = value;
                    this.save_config(cx);
                    this.rebuild_tray_menu();
                },
            ))
            .child(slider_row(
                view,
                cx,
                view.lang.t("IDS_AUTOREDUCT_STATUS"),
                view.settings.autoreduct_interval_value as f32,
                1.0,
                1440.0,
                format!("{} min.", view.settings.autoreduct_interval_value),
                |this, value, cx| {
                    this.settings.autoreduct_interval_value = value.round().clamp(1.0, 1440.0) as u32;
                    this.save_config(cx);
                    this.rebuild_tray_menu();
                },
            )),
    );

    let hotkey_label = if view.hotkey_capture {
        view.lang.t("IDS_HOTKEY_PRESS")
    } else if view.settings.hotkey_clean == 0 {
        view.lang.t("IDS_HOTKEY_NONE")
    } else {
        format_hotkey(view.settings.hotkey_clean)
    };

    column = column.child(
        widgets::card(&theme)
            .child(widgets::section_title(view.lang.t("IDS_TITLE_5"), &theme))
            .child(toggle(
                view,
                cx,
                "IDS_HOTKEY_CLEAN_CHK",
                view.settings.hotkey_clean_enable,
                false,
                |this, value, cx| {
                    this.settings.hotkey_clean_enable = value;
                    this.save_config(cx);
                    this.apply_hotkey(cx);
                },
            ))
            .child(
                widgets::row()
                    .child(
                        div()
                            .flex_1()
                            .text_size(u(13.0))
                            .child(view.lang.t("IDS_HOTKEY_CLEAN_CHK")),
                    )
                    .child(widgets::button(
                        hotkey_label,
                        &theme,
                        view.hotkey_capture,
                        false,
                        cx.listener(|this, _event, _window, cx| {
                            this.hotkey_capture = !this.hotkey_capture;
                            cx.notify();
                        }),
                    )),
            ),
    );

    column
}

// ---------------------------------------------------------------- appearance

fn appearance(view: &AppView, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;
    let mut column = div().flex().flex_col().gap(u(14.0));

    let flags = [
        "IDS_TRAYUSETRANSPARENCY_CHK",
        "IDS_TRAYSHOWBORDER_CHK",
        "IDS_TRAYROUNDCORNERS_CHK",
        "IDS_TRAYCHANGEBG_CHK",
        "IDS_TRAYUSEANTIALIASING_CHK",
    ];
    let mut basics = widgets::card(&theme)
        .child(widgets::section_title(view.lang.t("IDS_TITLE_1"), &theme));
    for key in flags {
        let value = match key {
            "IDS_TRAYUSETRANSPARENCY_CHK" => view.settings.tray_use_transparency,
            "IDS_TRAYSHOWBORDER_CHK" => view.settings.tray_show_border,
            "IDS_TRAYROUNDCORNERS_CHK" => view.settings.tray_round_corners,
            "IDS_TRAYCHANGEBG_CHK" => view.settings.tray_change_bg,
            _ => view.settings.tray_use_antialiasing,
        };
        basics = basics.child(toggle(view, cx, key, value, false, move |this, value, cx| {
            match key {
                "IDS_TRAYUSETRANSPARENCY_CHK" => this.settings.tray_use_transparency = value,
                "IDS_TRAYSHOWBORDER_CHK" => this.settings.tray_show_border = value,
                "IDS_TRAYROUNDCORNERS_CHK" => this.settings.tray_round_corners = value,
                "IDS_TRAYCHANGEBG_CHK" => this.settings.tray_change_bg = value,
                _ => this.settings.tray_use_antialiasing = value,
            }
            this.save_config(cx);
            this.refresh_icon();
        }));
    }
    column = column.child(basics);

    let mut fonts: Vec<String> = Vec::new();
    if !view.settings.tray_font_face.is_empty()
        && !view.font_names.contains(&view.settings.tray_font_face)
    {
        fonts.push(view.settings.tray_font_face.clone());
    }
    fonts.extend(view.font_names.iter().cloned());
    let font_choices = fonts.clone();

    let mut style = widgets::card(&theme)
        .child(widgets::section_title(view.lang.t("IDS_TITLE_6"), &theme))
        .child(
            widgets::row()
                .child(div().flex_1().text_size(u(13.0)).child(view.lang.t("IDS_FONT_HINT")))
                .child(
                    div().w(u(190.0)).child(widgets::select(
                        "font",
                        view.settings.tray_font_face.clone(),
                        options(&fonts),
                        view.open_select == Some("font"),
                        &theme,
                        cx.listener(|this, _event, _window, cx| {
                            this.open_select = flip(this.open_select, "font");
                            cx.notify();
                        }),
                        cx.listener(move |this, index, _window, cx| {
                            if let Some(name) = font_choices.get(*index).cloned() {
                                this.settings.tray_font_face = name;
                            }
                            this.open_select = None;
                            this.save_config(cx);
                            this.refresh_icon();
                            cx.notify();
                        }),
                    )),
                ),
        )
        .child(slider_row(
            view,
            cx,
            view.lang.t("IDS_FONT_SIZE"),
            view.settings.tray_font_size as f32,
            6.0,
            16.0,
            format!("{}", view.settings.tray_font_size),
            |this, value, cx| {
                this.settings.tray_font_size = value.round() as i32;
                this.save_config(cx);
                this.refresh_icon();
            },
        ))
        .child(slider_row(
            view,
            cx,
            view.lang.t("IDS_FONT_WEIGHT"),
            view.settings.tray_font_weight as f32,
            100.0,
            900.0,
            format!("{}", view.settings.tray_font_weight),
            |this, value, cx| {
                this.settings.tray_font_weight = value.round() as i32;
                this.save_config(cx);
                this.refresh_icon();
            },
        ));

    let colors = [
        ("text", "IDS_COLOR_TEXT_HINT", view.settings.tray_color_text),
        ("bg", "IDS_COLOR_BACKGROUND_HINT", view.settings.tray_color_bg),
        ("warning", "IDS_COLOR_WARNING_HINT", view.settings.tray_color_warning),
        ("danger", "IDS_COLOR_DANGER_HINT", view.settings.tray_color_danger),
    ];
    for (id, key, colorref) in colors {
        let rgb = settings::colorref_to_rgb(colorref);
        style = style.child(widgets::color_row(
            id,
            view.lang.t(key),
            rgb,
            view.open_color == Some(id),
            &theme,
            cx.listener(move |this, _event, _window, cx| {
                this.open_color = flip(this.open_color, id);
                cx.notify();
            }),
            cx.listener(move |this, event: &(usize, f32), _window, cx| {
                let (index, value) = *event;
                let (mut r, mut g, mut b) = settings::colorref_to_rgb(match id {
                    "text" => this.settings.tray_color_text,
                    "bg" => this.settings.tray_color_bg,
                    "warning" => this.settings.tray_color_warning,
                    _ => this.settings.tray_color_danger,
                });
                let channel = value.round().clamp(0.0, 255.0) as u8;
                match index {
                    0 => r = channel,
                    1 => g = channel,
                    _ => b = channel,
                }
                let updated = settings::rgb_to_colorref(r, g, b);
                match id {
                    "text" => this.settings.tray_color_text = updated,
                    "bg" => this.settings.tray_color_bg = updated,
                    "warning" => this.settings.tray_color_warning = updated,
                    _ => this.settings.tray_color_danger = updated,
                }
                this.save_config(cx);
                this.refresh_icon();
                cx.notify();
            }),
        ));
    }

    style = style.child(
        widgets::row()
            .child(
                div()
                    .flex_1()
                    .text_size(u(13.0))
                    .child(view.lang.t("IDS_TRAY_ICON_PREVIEW")),
            )
            .child(tray_preview(view)),
    );

    column = column.child(style);
    column
}

fn tray_preview(view: &AppView) -> Div {
    let (r, g, b) = settings::colorref_to_rgb(view.settings.tray_color_bg);
    let (tr, tg, tb) = settings::colorref_to_rgb(view.settings.tray_color_text);
    let radius = if view.settings.tray_round_corners {
        u(6.0)
    } else {
        u(0.0)
    };

    div()
        .size(u(40.0))
        .rounded(radius)
        .bg(gpui::rgb(
            ((r as u32) << 16) | ((g as u32) << 8) | b as u32,
        ))
        .flex()
        .items_center()
        .justify_center()
        .text_size(u(15.0))
        .font_weight(FontWeight::BOLD)
        .text_color(gpui::rgb(
            ((tr as u32) << 16) | ((tg as u32) << 8) | tb as u32,
        ))
        .child("50")
}

// ---------------------------------------------------------------------- tray

fn tray(view: &AppView, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;
    let mut column = div().flex().flex_col().gap(u(14.0));

    column = column.child(
        widgets::card(&theme)
            .child(widgets::section_title(view.lang.t("IDS_TITLE_7"), &theme))
            .child(slider_row(
                view,
                cx,
                view.lang.t("IDS_TRAYLEVELWARNING_HINT"),
                view.settings.tray_level_warning as f32,
                0.0,
                100.0,
                format!("{}%", view.settings.tray_level_warning),
                |this, value, cx| {
                    this.settings.tray_level_warning = value.round() as u32;
                    this.save_config(cx);
                    this.refresh_icon();
                },
            ))
            .child(slider_row(
                view,
                cx,
                view.lang.t("IDS_TRAYLEVELDANGER_HINT"),
                view.settings.tray_level_danger as f32,
                0.0,
                100.0,
                format!("{}%", view.settings.tray_level_danger),
                |this, value, cx| {
                    this.settings.tray_level_danger = value.round() as u32;
                    this.save_config(cx);
                    this.refresh_icon();
                },
            )),
    );

    let actions = [
        view.lang.t("IDS_TRAY_ACTION_1"),
        view.lang.t("IDS_TRAY_ACTION_2"),
        view.lang.t("IDS_TRAY_ACTION_3"),
    ];

    column = column.child(
        widgets::card(&theme)
            .child(widgets::section_title(view.lang.t("IDS_TITLE_8"), &theme))
            .child(action_row(view, cx, "action-dc", "IDS_TRAYACTIONSC_HINT", &actions, view.settings.tray_action_dc))
            .child(action_row(view, cx, "action-mc", "IDS_TRAYACTIONMC_HINT", &actions, view.settings.tray_action_mc)),
    );

    column = column.child(
        widgets::card(&theme)
            .child(widgets::section_title(view.lang.t("IDS_TITLE_9"), &theme))
            .child(toggle(
                view,
                cx,
                "IDS_SHOW_CLEAN_RESULT_CHK",
                view.settings.balloon_clean_results,
                false,
                |this, value, cx| {
                    this.settings.balloon_clean_results = value;
                    this.save_config(cx);
                },
            ))
            .child(toggle(
                view,
                cx,
                "IDS_NOTIFICATIONSOUND_CHK",
                view.settings.notifications_sound,
                false,
                |this, value, cx| {
                    this.settings.notifications_sound = value;
                    this.save_config(cx);
                },
            )),
    );

    column
}

fn action_row(
    view: &AppView,
    cx: &mut Context<AppView>,
    id: &'static str,
    key: &str,
    names: &[String],
    value: i32,
) -> Div {
    let theme = view.theme;
    let selected = names
        .get(value.clamp(0, 2) as usize)
        .cloned()
        .unwrap_or_default();

    widgets::row()
        .child(
            div()
                .flex_1()
                .text_size(u(13.0))
                .child(view.lang.t(key)),
        )
        .child(
            div().w(u(190.0)).child(widgets::select(
                id,
                selected,
                options(names),
                view.open_select == Some(id),
                &theme,
                cx.listener(move |this, _event, _window, cx| {
                    this.open_select = flip(this.open_select, id);
                    cx.notify();
                }),
                cx.listener(move |this, index, _window, cx| {
                    let picked = *index as i32;
                    if id == "action-dc" {
                        this.settings.tray_action_dc = picked;
                    } else {
                        this.settings.tray_action_mc = picked;
                    }
                    this.open_select = None;
                    this.save_config(cx);
                    cx.notify();
                }),
            )),
        )
}

// ------------------------------------------------------------------ advanced

/// A setting with a title, an explanation and its control on the right.
fn setting_row(
    theme: &crate::theme::Theme,
    title: String,
    hint: String,
    control: Div,
) -> Div {
    widgets::row()
        .child(
            div()
                .flex_1()
                // A flex item may not shrink below its content by default,
                // which would push the control out of the card; the hint has
                // to wrap instead.
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(u(2.0))
                .child(div().text_size(u(13.0)).text_color(theme.text).child(title))
                .child(
                    div()
                        .text_size(u(12.0))
                        .text_color(theme.text_muted)
                        .child(hint),
                ),
        )
        .child(div().w(u(190.0)).child(control))
}

/// Which releases count as updates and how the check reaches GitHub.
fn update_card(view: &AppView, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;

    let channels = vec![
        view.lang.t("IDS_UPDATE_CHANNEL_STABLE"),
        view.lang.t("IDS_UPDATE_CHANNEL_BETA"),
    ];
    let routes = vec![
        view.lang.t("IDS_UPDATE_ROUTE_AUTO"),
        view.lang.t("IDS_UPDATE_ROUTE_DIRECT"),
        view.lang.t("IDS_UPDATE_ROUTE_PROXY"),
    ];
    let proxies: Vec<String> = update::PROXY_PRESETS
        .iter()
        .map(|proxy| proxy.to_string())
        .collect();

    let channel_current = channels[view.settings.update_channel.as_u8() as usize].clone();
    let route_current = routes[view.settings.update_route.as_u8() as usize].clone();
    let proxy_current = view.settings.update_proxy.clone();

    widgets::card(&theme)
        .child(widgets::section_title(view.lang.t("IDS_UPDATE_TITLE"), &theme))
        .child(setting_row(
            &theme,
            view.lang.t("IDS_UPDATE_CHANNEL"),
            view.lang.t("IDS_UPDATE_CHANNEL_HINT"),
            widgets::select(
                "update-channel",
                channel_current,
                options(&channels),
                view.open_select == Some("update-channel"),
                &theme,
                cx.listener(|this, _event, _window, cx| {
                    this.open_select = flip(this.open_select, "update-channel");
                    cx.notify();
                }),
                cx.listener(|this, index: &usize, _window, cx| {
                    this.settings.update_channel = UpdateChannel::from_u8(*index as u8);
                    this.open_select = None;
                    this.save_config(cx);
                    cx.notify();
                }),
            ),
        ))
        .child(setting_row(
            &theme,
            view.lang.t("IDS_UPDATE_ROUTE"),
            view.lang.t("IDS_UPDATE_ROUTE_HINT"),
            widgets::select(
                "update-route",
                route_current,
                options(&routes),
                view.open_select == Some("update-route"),
                &theme,
                cx.listener(|this, _event, _window, cx| {
                    this.open_select = flip(this.open_select, "update-route");
                    cx.notify();
                }),
                cx.listener(|this, index: &usize, _window, cx| {
                    this.settings.update_route = UpdateRoute::from_u8(*index as u8);
                    this.open_select = None;
                    this.save_config(cx);
                    cx.notify();
                }),
            ),
        ))
        .child(setting_row(
            &theme,
            view.lang.t("IDS_UPDATE_PROXY"),
            view.lang.t("IDS_UPDATE_PROXY_HINT"),
            widgets::select(
                "update-proxy",
                proxy_current,
                options(&proxies),
                view.open_select == Some("update-proxy"),
                &theme,
                cx.listener(|this, _event, _window, cx| {
                    this.open_select = flip(this.open_select, "update-proxy");
                    cx.notify();
                }),
                cx.listener(|this, index: &usize, _window, cx| {
                    if let Some(proxy) = update::PROXY_PRESETS.get(*index) {
                        this.settings.update_proxy = proxy.to_string();
                    }
                    this.open_select = None;
                    this.save_config(cx);
                    cx.notify();
                }),
            ),
        ))
}

fn advanced(view: &AppView, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;
    let mut column = div().flex().flex_col().gap(u(14.0));

    column = column.child(
        widgets::card(&theme)
            .child(widgets::section_title(view.lang.t("IDS_TITLE_1"), &theme))
            .child(toggle(
                view,
                cx,
                "IDS_ALLOWSTANDBYLISTCLEANUP_CHK",
                view.settings.allow_standby_list_cleanup,
                false,
                |this, value, cx| {
                    this.settings.allow_standby_list_cleanup = value;
                    this.save_config(cx);
                    this.rebuild_tray_menu();
                },
            ))
            .child(toggle(
                view,
                cx,
                "IDS_LOGRESULTS_CHK",
                view.settings.log_clean_results,
                false,
                |this, value, cx| {
                    this.settings.log_clean_results = value;
                    this.save_config(cx);
                },
            )),
    );

    let mut tweak_card = widgets::card(&theme)
        .child(widgets::section_title(view.lang.t("IDS_REGISTRY_TWEAKS"), &theme));
    if !view.elevated {
        tweak_card = tweak_card.child(
            div()
                .text_size(u(12.0))
                .text_color(theme.warning)
                .child(view.lang.t("IDS_TWEAK_NOT_ADMIN")),
        );
    }
    for index in 0..tweaks::TWEAKS.len() {
        let (name, key) = tweaks::TWEAKS[index];
        let value = view.tweaks.get(index).map(|entry| entry.1).unwrap_or(false);
        tweak_card = tweak_card.child(widgets::checkbox(
            view.lang.t(key),
            value,
            &theme,
            !view.elevated,
            cx.listener(move |this, _event, _window, cx| {
                if this.dry_run {
                    return;
                }
                let wanted = !value;
                match tweaks::set(name, wanted) {
                    Ok(()) => {
                        if let Some(entry) = this.tweaks.get_mut(index) {
                            entry.1 = wanted;
                        }
                    }
                    Err(error) => {
                        let title = this.lang.t("IDS_TITLE_ADVANCED");
                        this.show_message(title, error);
                    }
                }
                cx.notify();
            }),
        ));
    }
    tweak_card = tweak_card.child(
        div()
            .text_size(u(12.0))
            .text_color(theme.text_muted)
            .child(view.lang.t("IDS_TWEAK_REBOOT")),
    );
    column = column.child(tweak_card);

    let mut config_card = widgets::card(&theme)
        .child(widgets::section_title(view.lang.t("IDS_CONFIG_FILE"), &theme))
        .child(
            div()
                .text_size(u(12.0))
                .text_color(theme.text_muted)
                .child(view.config_path.clone()),
        );
    if view.portable {
        config_card = config_card.child(
            div()
                .text_size(u(12.0))
                .text_color(theme.text_muted)
                .child(view.lang.t("IDS_PORTABLE_MODE")),
        );
    }
    config_card = config_card.child(
        widgets::row()
            .child(widgets::button(
                view.lang.t("IDS_OPEN_CONFIG_FOLDER"),
                &theme,
                false,
                false,
                cx.listener(|this, _event, _window, cx| {
                    this.open_config_folder();
                    cx.notify();
                }),
            ))
            .child(widgets::button(
                view.lang.t("IDS_RESET"),
                &theme,
                false,
                false,
                cx.listener(|this, _event, _window, cx| {
                    this.dialog = Some(Dialog::ConfirmReset);
                    cx.notify();
                }),
            )),
    );
    column = column.child(config_card);

    let status = if view.elevated {
        view.lang.t("IDS_ELEVATED")
    } else {
        view.lang.t("IDS_NOT_ELEVATED")
    };
    let mut elevation = widgets::card(&theme)
        .child(widgets::section_title(view.lang.t("IDS_ELEVATED"), &theme))
        .child(div().text_size(u(13.0)).child(status));
    if !view.elevated {
        elevation = elevation.child(widgets::button(
            view.lang.t("IDS_RELAUNCH_ADMIN"),
            &theme,
            true,
            false,
            cx.listener(|this, _event, _window, cx| {
                if this.dry_run {
                    return;
                }
                if memreduct_core::native::relaunch_as_admin(None) {
                    this.exit(cx);
                }
            }),
        ));
    }
    column = column.child(elevation);

    column = column.child(update_card(view, cx));

    column = column.child(
        widgets::card(&theme)
            .child(widgets::section_title(view.lang.t("IDS_HELP"), &theme))
            .child(
                widgets::row()
                    .child(widgets::button(
                        view.lang.t("IDS_WEBSITE"),
                        &theme,
                        false,
                        false,
                        cx.listener(|this, _event, _window, cx| {
                            this.open_website();
                            cx.notify();
                        }),
                    ))
                    .child(widgets::button(
                        view.lang.t("IDS_CHECKUPDATES"),
                        &theme,
                        false,
                        false,
                        cx.listener(|this, _event, _window, cx| {
                            this.start_update_check();
                            cx.notify();
                        }),
                    ))
                    .child(widgets::button(
                        view.lang.t("IDS_ABOUT"),
                        &theme,
                        false,
                        false,
                        cx.listener(|this, _event, _window, cx| {
                            this.dialog = Some(Dialog::About);
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .text_size(u(12.0))
                    .text_color(theme.text_muted)
                    .child(view.update_status.clone()),
            ),
    );

    column
}

/// Layout tests for the settings rows.
///
/// The harness is built from the application's manifest, which asks for
/// administrator rights and would keep it from starting, so build the tests
/// with `MEMREDUCT_TEST_MANIFEST=1` to get a manifest without that request.
#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, TestAppContext, point};
    use std::cell::Cell;
    use std::rc::Rc;

    type Count = Rc<Cell<usize>>;

    /// A row of the update card, with something clickable below it.
    struct Probe {
        open: bool,
        hint: &'static str,
        toggled: Count,
        picked: Count,
        below: Count,
    }

    impl gpui::Render for Probe {
        fn render(
            &mut self,
            _window: &mut gpui::Window,
            _cx: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            let theme = crate::theme::Theme::new(true);
            let toggled = self.toggled.clone();
            let picked = self.picked.clone();
            let below = self.below.clone();

            div()
                .w(px(360.0))
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(setting_row(
                    &theme,
                    "更新通道".to_string(),
                    self.hint.to_string(),
                    widgets::select(
                        "probe",
                        "稳定版",
                        vec![SharedString::from("稳定版"), SharedString::from("测试版")],
                        self.open,
                        &theme,
                        move |_event, _window, _cx| toggled.set(toggled.get() + 1),
                        move |_index, _window, _cx| picked.set(picked.get() + 1),
                    ),
                ))
                .child(
                    div()
                        .h(px(120.0))
                        .w_full()
                        .bg(theme.track)
                        .on_mouse_down(MouseButton::Left, move |_event, _window, _cx| {
                            below.set(below.get() + 1)
                        }),
                )
        }
    }

    fn probe(open: bool, hint: &'static str) -> (Probe, Count, Count, Count) {
        let toggled: Count = Rc::new(Cell::new(0));
        let picked: Count = Rc::new(Cell::new(0));
        let below: Count = Rc::new(Cell::new(0));
        let view = Probe {
            open,
            hint,
            toggled: toggled.clone(),
            picked: picked.clone(),
            below: below.clone(),
        };
        (view, toggled, picked, below)
    }

    #[gpui::test]
    fn a_long_hint_wraps_instead_of_pushing_the_control_out(cx: &mut TestAppContext) {
        let (view, toggled, _, _) = probe(
            false,
            "测试版提前提供新功能，稳定性可能不及稳定版。由测试版切换到稳定版后，需等到稳定版的版本号高于当前版本才会更新。",
        );
        let (_view, cx) = cx.add_window_view(|_window, _cx| view);

        // The control ends at the right edge of the 336px content box. A row
        // that cannot shrink pushes it out of sight, and nothing here hits it.
        for y in [16.0, 32.0, 48.0, 64.0, 80.0, 96.0, 112.0, 128.0] {
            cx.simulate_click(point(px(340.0), px(y)), Modifiers::none());
        }
        assert!(toggled.get() > 0, "the control is not where the row ends");
    }

    #[gpui::test]
    fn an_open_list_is_above_the_row_below_it(cx: &mut TestAppContext) {
        let (view, _, picked, below) = probe(true, "加速代理由第三方提供。");
        let (_view, cx) = cx.add_window_view(|_window, _cx| view);

        // Walk down the column of the control. Every click the open list
        // covers has to reach the list; the row below may only take the ones
        // under it, so a hit on that row followed by a hit on the list would
        // mean the row is painted over the list.
        let mut hits = String::new();
        let mut saw_list = false;
        let mut saw_below = false;
        for y in (20..=160).step_by(2) {
            let before = (picked.get(), below.get());
            cx.simulate_click(point(px(250.0), px(y as f32)), Modifiers::none());
            let after = (picked.get(), below.get());
            if after.0 > before.0 {
                assert!(!saw_below, "the row below covers the list at y={y}: {hits}");
                saw_list = true;
                hits.push('L');
            } else if after.1 > before.1 {
                saw_below = true;
                hits.push('B');
            } else {
                hits.push('.');
            }
        }
        println!("hits from y=20 to 160: {hits}");
        assert!(saw_list, "no click reached the open list: {hits}");
        assert!(saw_below, "the row below was never reached: {hits}");
    }

    // ------------------------------------------------------ the whole window

    use crate::app::AppView;
    use gpui::VisualTestContext;
    use memreduct_core::config::Config;
    use memreduct_core::i18n;
    use memreduct_core::settings::Settings;

    /// The real application view in a window, wired to a throwaway
    /// configuration file. Privileged controls stay disabled, so a blind scan
    /// cannot change the machine.
    fn app_window<'a>(
        cx: &'a mut TestAppContext,
        name: &str,
        settings: Settings,
        page: Page,
    ) -> (gpui::Entity<AppView>, &'a mut VisualTestContext) {
        let path = std::env::temp_dir().join(format!(
            "memreduct-pages-{}-{name}.ini",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let config = Config::load_from(path, false);

        cx.add_window_view(move |_window, cx| {
            let mut view = AppView::new_for_test(config, settings, cx);
            view.page = page;
            view.elevated = false;
            view
        })
    }

    /// Everything a click on the page can change.
    fn snapshot(view: &gpui::Entity<AppView>, cx: &mut VisualTestContext) -> String {
        view.update(cx, |this, _cx| {
            format!(
                "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{}|{}",
                this.page,
                this.dialog,
                this.open_select,
                this.open_color,
                this.hotkey_capture,
                this.settings,
                this.last_clean,
                this.update_status,
                this.lang.name,
            )
        })
    }

    #[gpui::test]
    fn every_page_renders_in_both_themes_and_both_languages(cx: &mut TestAppContext) {
        for (page, _) in PAGES {
            for dark in [true, false] {
                for language in [i18n::ENGLISH, i18n::CHINESE] {
                    for scale in [0.75_f32, 1.0, 1.5, 2.0] {
                        let mut settings = Settings::default();
                        settings.use_dark_theme = dark;
                        settings.language = language.to_string();
                        settings.ui_scale = scale;

                        let (view, vcx) = app_window(cx, "matrix", settings, page);
                        vcx.update(|window, cx| { let _ = window.draw(cx); });
                        view.update(vcx, |this, _cx| {
                            assert_eq!(this.page, page);
                            assert!(this.dialog.is_none());
                            assert_eq!(this.lang.name, language);
                        });
                    }
                }
            }
        }
    }

    #[gpui::test]
    fn every_dialog_renders_and_closes(cx: &mut TestAppContext) {
        let (view, vcx) = app_window(cx, "dialogs", Settings::default(), Page::Overview);

        for dialog in [
            Dialog::ConfirmClean {
                regions: "- Working set".to_string(),
            },
            Dialog::ConfirmReset,
            Dialog::ConfirmFreeze {
                region: cleaner::STANDBY_LIST,
            },
            Dialog::Message {
                title: "Title".to_string(),
                text: "Text".to_string(),
            },
            Dialog::Update {
                title: "Title".to_string(),
                text: "Text".to_string(),
                url: "https://example.invalid/".to_string(),
            },
            Dialog::About,
        ] {
            view.update(vcx, |this, cx| {
                this.dialog = Some(dialog.clone());
                cx.notify();
            });
            vcx.update(|window, cx| { let _ = window.draw(cx); });

            // A click somewhere in the middle of the overlay must not panic.
            vcx.simulate_click(point(px(450.0), px(320.0)), Modifiers::none());

            view.update(vcx, |this, cx| {
                this.dialog = None;
                this.dont_ask = false;
                cx.notify();
            });
            vcx.update(|window, cx| { let _ = window.draw(cx); });
            view.update(vcx, |this, _cx| {
                assert!(this.dialog.is_none());
                assert!(!this.cleaning, "a dry run starts no cleaning");
            });
        }
    }

    #[gpui::test]
    fn clicking_all_over_a_page_never_panics_and_changes_something(cx: &mut TestAppContext) {
        for (page, _) in PAGES {
            let (view, vcx) = app_window(cx, "scan", Settings::default(), page);
            let bounds = vcx.update(|window, _cx| window.bounds());
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);

            let mut changes = 0usize;
            let mut clicks = 0usize;
            // The sidebar is left out: a click there would leave the page.
            let mut y = 0.0_f32;
            while y < height {
                let mut x = 180.0_f32;
                while x < width {
                    let before = snapshot(&view, vcx);
                    vcx.simulate_click(point(px(x), px(y)), Modifiers::none());
                    let after = snapshot(&view, vcx);
                    clicks += 1;
                    if before != after {
                        changes += 1;
                    }

                    // Put the page back the way it was, so the next click
                    // tests the page rather than whatever the last one opened.
                    view.update(vcx, |this, cx| {
                        this.dialog = None;
                        this.dont_ask = false;
                        this.open_select = None;
                        this.open_color = None;
                        this.hotkey_capture = false;
                        this.page = page;
                        this.settings = Settings::default();
                        cx.notify();
                    });
                    vcx.update(|window, cx| { let _ = window.draw(cx); });

                    x += 40.0;
                }
                y += 20.0;
            }

            println!("{page:?}: {changes} of {clicks} clicks changed the state");
            assert!(clicks > 0, "the window is too small to scan");
            assert!(
                changes > 0,
                "no click on {page:?} reached a control - the page is not laid out where the scan looks"
            );
        }
    }

    #[gpui::test]
    fn every_page_survives_the_smallest_and_a_large_window(cx: &mut TestAppContext) {
        use std::ops::Deref;

        for (width, height) in [(680.0_f32, 480.0_f32), (1280.0, 800.0)] {
            for (page, _) in PAGES {
                let path = std::env::temp_dir().join(format!(
                    "memreduct-pages-{}-size.ini",
                    std::process::id()
                ));
                let _ = std::fs::remove_file(&path);
                let config = Config::load_from(path, false);

                let window = cx.open_window(gpui::size(px(width), px(height)), move |_window, cx| {
                    let mut view = AppView::new_for_test(config, Settings::default(), cx);
                    view.page = page;
                    // Privileges are simulated: the controls that only an
                    // administrator may use are enabled, and everything they
                    // would do to the machine is still blocked by dry_run.
                    view.elevated = true;
                    view
                });
                let view = window.root(cx).expect("the window has a root view");
                let mut vcx = VisualTestContext::from_window(*window.deref(), cx);
                vcx.run_until_parked();
                vcx.update(|window, cx| { let _ = window.draw(cx); });

                let mut changes = 0usize;
                let mut clicks = 0usize;
                let mut y = 0.0_f32;
                while y < height {
                    let mut x = 180.0_f32;
                    while x < width {
                        clicks += 1;
                        let before = snapshot(&view, &mut vcx);
                        vcx.simulate_click(point(px(x), px(y)), Modifiers::none());
                        if before != snapshot(&view, &mut vcx) {
                            changes += 1;
                        }
                        view.update(&mut vcx, |this, cx| {
                            this.dialog = None;
                            this.dont_ask = false;
                            this.open_select = None;
                            this.open_color = None;
                            this.hotkey_capture = false;
                            this.page = page;
                            this.settings = Settings::default();
                            cx.notify();
                        });
                        vcx.update(|window, cx| { let _ = window.draw(cx); });
                        x += 60.0;
                    }
                    y += 40.0;
                }

                println!(
                    "{page:?} at {width}x{height}: {changes} of {clicks} clicks changed the state"
                );
                assert!(
                    changes > 0,
                    "{page:?} at {width}x{height}: no click reached a control"
                );
            }
        }
    }
}
