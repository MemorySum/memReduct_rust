//! Self-drawn controls. GPUI ships no widget set of its own, so the few
//! controls this application needs are built from styled divs.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, Bounds, Div, MouseButton, MouseDownEvent, Pixels, SharedString, Window, canvas, deferred,
    div, px, relative,
};

use crate::theme::Theme;

thread_local! {
    /// Interface scale, applied to every length the UI draws.
    static SCALE: Cell<f32> = const { Cell::new(1.0) };
}

pub fn set_scale(scale: f32) {
    SCALE.with(|cell| cell.set(scale));
}

/// A device-pixel length that follows the interface scale.
pub fn u(value: f32) -> Pixels {
    px(value * SCALE.with(|cell| cell.get()))
}

pub fn card(theme: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(u(8.0))
        .p(u(12.0))
        .rounded(u(8.0))
        .border_1()
        .border_color(theme.card_border)
        .bg(theme.card_bg)
}

pub fn section_title(label: impl Into<SharedString>, theme: &Theme) -> Div {
    let label: SharedString = label.into();
    div()
        .text_size(u(12.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(theme.text_muted)
        .child(label)
}

pub fn row() -> Div {
    div().flex().items_center().justify_between().gap(u(12.0))
}

pub fn button(
    label: impl Into<SharedString>,
    theme: &Theme,
    primary: bool,
    disabled: bool,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let label: SharedString = label.into();
    let (background, foreground, hover) = if disabled {
        (theme.track, theme.text_muted, theme.track)
    } else if primary {
        (theme.accent, theme.accent_text, theme.accent)
    } else {
        (theme.card_bg, theme.text, theme.track)
    };

    let base = div()
        .px(u(12.0))
        .py(u(5.0))
        .rounded(u(6.0))
        .border_1()
        .border_color(if primary && !disabled {
            theme.accent
        } else {
            theme.card_border
        })
        .bg(background)
        .text_color(foreground)
        .text_size(u(13.0))
        .child(label);

    if disabled {
        base.opacity(0.55)
    } else {
        base.cursor_pointer()
            .hover(move |style| style.bg(hover))
            .on_mouse_down(MouseButton::Left, on_click)
    }
}

pub fn checkbox(
    label: impl Into<SharedString>,
    checked: bool,
    theme: &Theme,
    disabled: bool,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let label: SharedString = label.into();
    let mark = if checked {
        div().size(u(7.0)).rounded(u(4.0)).bg(theme.accent_text)
    } else {
        div()
    };

    let base = div()
        .flex()
        .items_center()
        .gap(u(8.0))
        .py(u(2.0))
        .text_size(u(13.0))
        .text_color(if disabled { theme.text_muted } else { theme.text })
        .child(
            div()
                .size(u(15.0))
                .rounded(u(4.0))
                .border_1()
                .border_color(if checked {
                    theme.accent
                } else {
                    theme.card_border
                })
                .bg(if checked { theme.accent } else { theme.window_bg })
                .flex()
                .items_center()
                .justify_center()
                .child(mark),
        )
        .child(label);

    if disabled {
        base.opacity(0.55)
    } else {
        base.cursor_pointer().on_mouse_down(MouseButton::Left, on_click)
    }
}

/// A horizontal usage bar.
pub fn progress(ratio: f32, theme: &Theme, color: gpui::Hsla) -> Div {
    div()
        .relative()
        .h(u(6.0))
        .w_full()
        .rounded(u(3.0))
        .bg(theme.track)
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .h_full()
                .w(relative(ratio.clamp(0.0, 1.0)))
                .rounded(u(3.0))
                .bg(color),
        )
}

/// A click-and-drag slider. The value is reported through `on_change`.
pub fn slider(
    value: f32,
    min: f32,
    max: f32,
    theme: &Theme,
    on_change: impl Fn(&f32, &mut Window, &mut App) + 'static,
) -> Div {
    let ratio = if max > min {
        ((value - min) / (max - min)).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let bounds = Rc::new(Cell::new(None::<Bounds<Pixels>>));
    let dragging = Rc::new(Cell::new(false));
    let on_change = Rc::new(on_change);

    let apply = {
        let bounds = bounds.clone();
        let on_change = on_change.clone();
        move |x: Pixels, window: &mut Window, cx: &mut App| {
            if let Some(bounds) = bounds.get() {
                let width = f32::from(bounds.size.width);
                if width <= 0.0 {
                    return;
                }
                let t = ((f32::from(x) - f32::from(bounds.origin.x)) / width).clamp(0.0, 1.0);
                on_change(&(min + t * (max - min)), window, cx);
            }
        }
    };

    let prepaint_bounds = bounds.clone();
    let down_apply = apply.clone();
    let move_apply = apply.clone();
    let down_dragging = dragging.clone();
    let move_dragging = dragging.clone();
    let up_dragging = dragging.clone();
    let up_out_dragging = dragging.clone();

    div()
        .relative()
        .h(u(20.0))
        .w_full()
        .cursor_pointer()
        .child(
            canvas(
                move |bounds, _window, _cx| prepaint_bounds.set(Some(bounds)),
                |_bounds, _state, _window, _cx| {},
            )
            .absolute()
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .top(u(8.0))
                .h(u(4.0))
                .w_full()
                .rounded(u(2.0))
                .bg(theme.track),
        )
        .child(
            div()
                .absolute()
                .top(u(8.0))
                .h(u(4.0))
                .w(relative(ratio))
                .rounded(u(2.0))
                .bg(theme.accent),
        )
        .child(
            div()
                .absolute()
                .top(u(4.0))
                .left(relative(ratio))
                .ml(u(-6.0))
                .size(u(12.0))
                .rounded(u(6.0))
                .border_1()
                .border_color(theme.accent)
                .bg(theme.text),
        )
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            down_dragging.set(true);
            down_apply(event.position.x, window, cx);
        })
        .on_mouse_move(move |event, window, cx| {
            if move_dragging.get() {
                move_apply(event.position.x, window, cx);
            }
        })
        .on_mouse_up(MouseButton::Left, move |_event, _window, _cx| {
            up_dragging.set(false);
        })
        .on_mouse_up_out(MouseButton::Left, move |_event, _window, _cx| {
            up_out_dragging.set(false);
        })
}

/// A drop-down list that expands in place.
pub fn select(
    id: &'static str,
    current: impl Into<SharedString>,
    options: Vec<SharedString>,
    open: bool,
    theme: &Theme,
    on_toggle: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_pick: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> Div {
    let current: SharedString = current.into();
    let on_pick = Rc::new(on_pick);

    let mut list = div()
        .id(id)
        .absolute()
        .top(relative(1.0))
        .left_0()
        .w_full()
        .max_h(u(220.0))
        .overflow_y_scroll()
        .py(u(4.0))
        .rounded(u(6.0))
        .border_1()
        .border_color(theme.card_border)
        .bg(theme.card_bg);

    for (index, option) in options.into_iter().enumerate() {
        let pick = on_pick.clone();
        list = list.child(
            div()
                .px(u(10.0))
                .py(u(4.0))
                .text_size(u(13.0))
                .text_color(theme.text)
                .cursor_pointer()
                .hover(|style| style.bg(theme.track))
                .on_mouse_down(MouseButton::Left, move |_event, window, cx| pick(&index, window, cx))
                .child(option),
        );
    }

    let mut container = div().relative().child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(u(8.0))
            .px(u(10.0))
            .py(u(4.0))
            .rounded(u(6.0))
            .border_1()
            .border_color(theme.card_border)
            .bg(theme.window_bg)
            .text_size(u(13.0))
            .text_color(theme.text)
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, on_toggle)
            .child(div().truncate().child(current))
            .child(div().text_color(theme.text_muted).child(if open { "▴" } else { "▾" })),
    );

    if open {
        // The list keeps its place in the layout but is painted after every
        // other element, so the rows and cards below the control cannot
        // cover it.
        container = container.child(deferred(list));
    }

    container
}

/// A label, a colour swatch and, while expanded, three channel sliders.
pub fn color_row(
    id: &'static str,
    label: impl Into<SharedString>,
    rgb: (u8, u8, u8),
    open: bool,
    theme: &Theme,
    on_toggle: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_channel: impl Fn(&(usize, f32), &mut Window, &mut App) + 'static,
) -> Div {
    let label: SharedString = label.into();
    let on_channel = Rc::new(on_channel);
    let swatch = gpui::rgb(
        ((rgb.0 as u32) << 16) | ((rgb.1 as u32) << 8) | rgb.2 as u32,
    );

    let mut container = div().flex().flex_col().gap(u(4.0)).child(
        row()
            .child(div().text_size(u(13.0)).text_color(theme.text).child(label))
            .child(
                div()
                    .size(u(22.0))
                    .rounded(u(5.0))
                    .border_1()
                    .border_color(theme.card_border)
                    .bg(swatch)
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, on_toggle),
            ),
    );

    if open {
        let channels = [("R", rgb.0), ("G", rgb.1), ("B", rgb.2)];
        let mut panel = div().flex().flex_col().gap(u(2.0)).pl(u(8.0));
        for (index, (name, value)) in channels.into_iter().enumerate() {
            let change = on_channel.clone();
            panel = panel.child(
                row()
                    .child(
                        div()
                            .w(u(16.0))
                            .text_size(u(12.0))
                            .text_color(theme.text_muted)
                            .child(name),
                    )
                    .child(
                        div()
                            .w(u(70.0))
                            .text_size(u(12.0))
                            .text_color(theme.text)
                            .child(format!("{value}")),
                    )
                    .child(slider(
                        value as f32,
                        0.0,
                        255.0,
                        theme,
                        move |value, window, cx| change(&(index, *value), window, cx),
                    )),
            );
        }
        container = container.child(panel);
    }

    let _ = id;
    container
}
