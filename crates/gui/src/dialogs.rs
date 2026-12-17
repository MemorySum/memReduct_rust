//! The modal overlay: confirmations, messages and the about box.

use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, MouseButton, div};
use memreduct_core::{APP_NAME, APP_VERSION};

use crate::app::{AppView, Dialog};
use crate::widgets::{self, u};

pub fn title(view: &AppView, dialog: &Dialog) -> String {
    match dialog {
        Dialog::ConfirmClean { .. } => view.lang.t("IDS_CLEAN"),
        Dialog::ConfirmReset => view.lang.t("IDS_RESET"),
        Dialog::ConfirmFreeze { .. } => view.lang.t("IDS_TITLE_3"),
        Dialog::Message { title, .. } => title.clone(),
        Dialog::Update { title, .. } => title.clone(),
        Dialog::About => view.lang.t("IDS_ABOUT"),
    }
}

/// The dimmed backdrop and the dialog card, or nothing when no dialog is open.
pub fn overlay(view: &AppView, cx: &mut Context<AppView>) -> Div {
    let Some(dialog) = &view.dialog else {
        return div();
    };

    let theme = view.theme;
    let heading = title(view, dialog);

    let body = match dialog {
        Dialog::ConfirmClean { regions } => confirm_clean(view, regions, cx),
        Dialog::ConfirmReset => confirm_reset(view, cx),
        Dialog::ConfirmFreeze { region } => confirm_freeze(view, *region, cx),
        Dialog::Message { text, .. } => message(view, text, cx),
        Dialog::Update { text, url, .. } => update_available(view, text, url, cx),
        Dialog::About => about(view, cx),
    };

    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .bg(theme.overlay)
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(MouseButton::Left, |_event, _window, _cx| {})
        .child(
            div()
                .w(u(430.0))
                .flex()
                .flex_col()
                .gap(u(10.0))
                .p(u(18.0))
                .rounded(u(10.0))
                .border_1()
                .border_color(theme.card_border)
                .bg(theme.card_bg)
                .child(
                    div()
                        .text_size(u(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(heading),
                )
                .child(body),
        )
}

fn buttons(view: &AppView, yes: String, no: String, cx: &mut Context<AppView>, on_yes: impl Fn(&mut AppView, &mut Context<AppView>) + 'static, on_no: impl Fn(&mut AppView, &mut Context<AppView>) + 'static) -> Div {
    let theme = view.theme;
    div()
        .flex()
        .items_center()
        .justify_end()
        .gap(u(8.0))
        .child(widgets::button(
            no,
            &theme,
            false,
            false,
            cx.listener(move |this, _event, _window, cx| {
                on_no(this, cx);
                cx.notify();
            }),
        ))
        .child(widgets::button(
            yes,
            &theme,
            true,
            false,
            cx.listener(move |this, _event, _window, cx| {
                on_yes(this, cx);
                cx.notify();
            }),
        ))
}

fn confirm_clean(view: &AppView, regions: &str, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;
    div()
        .flex()
        .flex_col()
        .gap(u(10.0))
        .child(
            div()
                .text_size(u(13.0))
                .child(view.lang.t("IDS_QUESTION")),
        )
        .child(
            div()
                .text_size(u(12.0))
                .text_color(theme.text_muted)
                .child(regions.to_string()),
        )
        .child(widgets::checkbox(
            view.lang.t("IDS_QUESTION_FLAG_CHK"),
            view.dont_ask,
            &theme,
            false,
            cx.listener(|this, _event, _window, cx| {
                this.dont_ask = !this.dont_ask;
                cx.notify();
            }),
        ))
        .child(buttons(
            view,
            view.lang.t("IDS_YES"),
            view.lang.t("IDS_NO"),
            cx,
            |this, cx| this.confirm_clean(cx),
            |this, _cx| {
                this.dont_ask = false;
                this.dialog = None;
            },
        ))
}

fn confirm_reset(view: &AppView, cx: &mut Context<AppView>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(u(10.0))
        .child(
            div()
                .text_size(u(13.0))
                .child(view.lang.t("IDS_QUESTION_RESET")),
        )
        .child(buttons(
            view,
            view.lang.t("IDS_YES"),
            view.lang.t("IDS_NO"),
            cx,
            |this, cx| {
                this.dialog = None;
                this.reset_settings(cx);
            },
            |this, _cx| this.dialog = None,
        ))
}

fn confirm_freeze(view: &AppView, region: u32, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;
    div()
        .flex()
        .flex_col()
        .gap(u(10.0))
        .child(
            div()
                .text_size(u(13.0))
                .child(view.lang.t("IDS_QUESTION_WARNING")),
        )
        .child(widgets::checkbox(
            view.lang.t("IDS_QUESTION_FLAG_CHK"),
            view.dont_ask,
            &theme,
            false,
            cx.listener(|this, _event, _window, cx| {
                this.dont_ask = !this.dont_ask;
                cx.notify();
            }),
        ))
        .child(buttons(
            view,
            view.lang.t("IDS_YES"),
            view.lang.t("IDS_NO"),
            cx,
            move |this, cx| {
                this.settings.reduct_mask |= region;
                this.freeze_warned = this.dont_ask;
                this.dont_ask = false;
                this.dialog = None;
                this.save_config(cx);
                this.rebuild_tray_menu();
            },
            |this, _cx| {
                this.dont_ask = false;
                this.dialog = None;
            },
        ))
}

fn message(view: &AppView, text: &str, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;
    div()
        .flex()
        .flex_col()
        .gap(u(10.0))
        .child(div().text_size(u(13.0)).child(text.to_string()))
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .child(widgets::button(
                    view.lang.t("IDS_OK"),
                    &theme,
                    true,
                    false,
                    cx.listener(|this, _event, _window, cx| {
                        this.dialog = None;
                        cx.notify();
                    }),
                )),
        )
}

fn update_available(view: &AppView, text: &str, url: &str, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;
    let url = url.to_string();

    div()
        .flex()
        .flex_col()
        .gap(u(10.0))
        .child(div().text_size(u(13.0)).child(text.to_string()))
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(u(8.0))
                .child(widgets::button(
                    view.lang.t("IDS_OK"),
                    &theme,
                    false,
                    false,
                    cx.listener(|this, _event, _window, cx| {
                        this.dialog = None;
                        cx.notify();
                    }),
                ))
                .child(widgets::button(
                    view.lang.t("IDS_UPDATE_DOWNLOAD"),
                    &theme,
                    true,
                    false,
                    cx.listener(move |this, _event, _window, cx| {
                        this.open_url(&url);
                        this.dialog = None;
                        cx.notify();
                    }),
                )),
        )
}

fn about(view: &AppView, cx: &mut Context<AppView>) -> Div {
    let theme = view.theme;
    let status = if view.elevated {
        view.lang.t("IDS_ELEVATED")
    } else {
        view.lang.t("IDS_NOT_ELEVATED")
    };

    div()
        .flex()
        .flex_col()
        .gap(u(8.0))
        .child(
            div()
                .text_size(u(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("{APP_NAME} v{APP_VERSION}")),
        )
        .child(
            div()
                .text_size(u(12.0))
                .text_color(theme.text_muted)
                .child(view.lang.t("IDS_ABOUT_TEXT")),
        )
        .child(
            div()
                .text_size(u(12.0))
                .text_color(theme.text_muted)
                .child(view.lang.t("IDS_LICENSE_NOTE")),
        )
        .child(div().text_size(u(12.0)).child(status))
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(u(8.0))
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
                    view.lang.t("IDS_CLOSE"),
                    &theme,
                    true,
                    false,
                    cx.listener(|this, _event, _window, cx| {
                        this.dialog = None;
                        cx.notify();
                    }),
                )),
        )
}
