//! Physical memory usage history, drawn as a filled area chart.

use gpui::prelude::*;
use gpui::{
    Background, BorderStyle, Bounds, Corners, Edges, PathBuilder, Pixels, PaintQuad, Window, canvas,
    point, px, relative, transparent_black,
};

use crate::theme::Theme;
use crate::widgets::u;

/// Number of samples the graph spans; one sample per second.
pub const SLOTS: usize = 120;

pub fn graph(history: Vec<f32>, theme: &Theme) -> impl IntoElement {
    let grid = theme.divider;
    let line = theme.accent;
    let area = gpui::Hsla {
        a: 0.2,
        ..theme.accent
    };

    canvas(
        |_bounds: Bounds<Pixels>, _window: &mut Window, _cx: &mut gpui::App| {},
        move |bounds: Bounds<Pixels>, _state: (), window: &mut Window, _cx: &mut gpui::App| {
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            if width <= 0.0 || height <= 0.0 {
                return;
            }

            for step in [0.25_f32, 0.5, 0.75] {
                let y = bounds.origin.y + px(height * step);
                window.paint_quad(PaintQuad {
                    bounds: Bounds::from_corners(
                        point(bounds.origin.x, y),
                        point(bounds.origin.x + px(width), y + px(1.0)),
                    ),
                    corner_radii: Corners::default(),
                    background: Background::from(grid),
                    border_widths: Edges::default(),
                    border_color: transparent_black(),
                    border_style: BorderStyle::Solid,
                });
            }

            if history.len() < 2 {
                return;
            }

            let count = history.len();
            let step = width / (SLOTS - 1) as f32;
            let first = bounds.origin.x + px(width - step * (count - 1) as f32);
            let bottom = bounds.origin.y + px(height);

            let mut area_path = PathBuilder::fill();
            let mut line_path = PathBuilder::stroke(px(1.5));

            for (index, value) in history.iter().enumerate() {
                let x = first + px(step * index as f32);
                let y = bounds.origin.y + px(height * (1.0 - (value / 100.0).clamp(0.0, 1.0)));
                if index == 0 {
                    area_path.move_to(point(x, y));
                    line_path.move_to(point(x, y));
                } else {
                    area_path.line_to(point(x, y));
                    line_path.line_to(point(x, y));
                }
            }

            let last = first + px(step * (count - 1) as f32);
            area_path.line_to(point(last, bottom));
            area_path.line_to(point(first, bottom));

            if let Ok(path) = area_path.build() {
                window.paint_path(path, area);
            }
            if let Ok(path) = line_path.build() {
                window.paint_path(path, line);
            }
        },
    )
    .h(u(110.0))
    .w(relative(1.0))
}
