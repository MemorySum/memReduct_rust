//! Dynamic tray icon: the memory usage percentage drawn on a small bitmap.

use crate::settings::{self, Settings};
use crate::util::to_wide;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, CLEARTYPE_QUALITY, CreateCompatibleDC, CreateDIBSection,
    CreateFontIndirectW, CreatePen, CreateSolidBrush, DIB_RGB_COLORS, DT_CENTER, DT_NOCLIP,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, FillRect, GdiFlush,
    GetDC, LOGFONTW, NONANTIALIASED_QUALITY, PS_SOLID, ReleaseDC, RoundRect, SelectObject,
    SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};

#[derive(Clone, Debug, PartialEq)]
pub struct IconStyle {
    pub text_color: (u8, u8, u8),
    pub background_color: (u8, u8, u8),
    pub warning_color: (u8, u8, u8),
    pub danger_color: (u8, u8, u8),
    pub warning_level: u32,
    pub danger_level: u32,
    pub change_background: bool,
    pub transparent: bool,
    pub border: bool,
    pub round_corners: bool,
    pub antialiasing: bool,
    pub font_face: String,
    pub font_size: i32,
    pub font_weight: i32,
}

impl From<&Settings> for IconStyle {
    fn from(s: &Settings) -> Self {
        Self {
            text_color: settings::colorref_to_rgb(s.tray_color_text),
            background_color: settings::colorref_to_rgb(s.tray_color_bg),
            warning_color: settings::colorref_to_rgb(s.tray_color_warning),
            danger_color: settings::colorref_to_rgb(s.tray_color_danger),
            warning_level: s.tray_level_warning,
            danger_level: s.tray_level_danger,
            change_background: s.tray_change_bg,
            transparent: s.tray_use_transparency,
            border: s.tray_show_border,
            round_corners: s.tray_round_corners,
            antialiasing: s.tray_use_antialiasing,
            font_face: s.tray_font_face.clone(),
            font_size: s.tray_font_size,
            font_weight: s.tray_font_weight,
        }
    }
}

/// RGBA pixels, top-down, ready for `CreateIcon`.
#[derive(Clone, Debug)]
pub struct IconPixels {
    pub rgba: Vec<u8>,
    pub width: i32,
    pub height: i32,
}

/// Size of a small icon in the current DPI configuration.
pub fn system_icon_size() -> i32 {
    // SAFETY: GetSystemMetrics has no preconditions.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
    if size <= 0 {
        16
    } else {
        size
    }
}

fn colorref(c: (u8, u8, u8)) -> u32 {
    settings::rgb_to_colorref(c.0, c.1, c.2)
}

/// Colours the original would pick for this usage level.
fn resolve_colors(percent: u32, style: &IconStyle) -> ((u8, u8, u8), (u8, u8, u8), bool) {
    let danger = percent >= style.danger_level;
    let warning = percent >= style.warning_level;
    if !(danger || warning) {
        return (style.text_color, style.background_color, style.transparent);
    }
    let level_color = if danger {
        style.danger_color
    } else {
        style.warning_color
    };
    if style.change_background {
        (style.text_color, level_color, false)
    } else {
        (level_color, style.background_color, style.transparent)
    }
}

fn inside_round_rect(x: f32, y: f32, size: f32) -> bool {
    // Matches RoundRect(.., width = size - 2, height = size / 2).
    let rx = (size - 2.0) / 2.0;
    let ry = size / 4.0;
    let dx = if x < rx {
        rx - x
    } else if x > size - rx {
        x - (size - rx)
    } else {
        0.0
    };
    let dy = if y < ry {
        ry - y
    } else if y > size - ry {
        y - (size - ry)
    } else {
        0.0
    };
    if dx == 0.0 || dy == 0.0 {
        return true;
    }
    (dx / rx) * (dx / rx) + (dy / ry) * (dy / ry) <= 1.0
}

fn empty_pixels(size: i32) -> IconPixels {
    IconPixels {
        rgba: vec![0u8; (size * size * 4) as usize],
        width: size,
        height: size,
    }
}

/// Draw the percentage and return the pixels.
pub fn render(percent: u32, style: &IconStyle, size: i32) -> IconPixels {
    let size = size.clamp(8, 256);
    let (text_color, background_color, transparent) = resolve_colors(percent, style);
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    // SAFETY: all GDI objects created here are deleted before returning, and
    // the DIB section is only read through its own pixel buffer.
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return empty_pixels(size);
        }
        let hdc = CreateCompatibleDC(screen);
        ReleaseDC(std::ptr::null_mut(), screen);
        if hdc.is_null() {
            return empty_pixels(size);
        }

        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0,
                ..std::mem::zeroed()
            },
            bmiColors: [std::mem::zeroed()],
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            hdc,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        if bitmap.is_null() || bits.is_null() {
            DeleteDC(hdc);
            return empty_pixels(size);
        }
        let previous_bitmap = SelectObject(hdc, bitmap as _);

        let rect = RECT {
            left: 0,
            top: 0,
            right: size,
            bottom: size,
        };
        let brush = CreateSolidBrush(colorref(background_color));
        FillRect(hdc, &rect, brush);

        let pen_color = if style.border {
            text_color
        } else {
            background_color
        };
        let pen = CreatePen(PS_SOLID, 1, colorref(pen_color));
        let previous_pen = SelectObject(hdc, pen as _);
        let previous_brush = SelectObject(hdc, brush as _);
        if style.round_corners {
            RoundRect(hdc, 0, 0, size, size, size - 2, size / 2);
        }
        SelectObject(hdc, previous_brush);
        SelectObject(hdc, previous_pen);

        let face = to_wide(&style.font_face);
        let mut logfont: LOGFONTW = std::mem::zeroed();
        logfont.lfHeight = -(((style.font_size as f32 * size as f32) / 11.0).round() as i32).max(6);
        logfont.lfWeight = style.font_weight;
        logfont.lfCharSet = 1; // DEFAULT_CHARSET
        logfont.lfQuality = if style.antialiasing {
            CLEARTYPE_QUALITY
        } else {
            NONANTIALIASED_QUALITY
        };
        let face_len = face.len().min(logfont.lfFaceName.len());
        logfont.lfFaceName[..face_len].copy_from_slice(&face[..face_len]);
        let font = CreateFontIndirectW(&logfont);
        let previous_font = SelectObject(hdc, font as _);

        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, colorref(text_color));
        let text = to_wide(&percent.to_string());
        let mut text_rect = rect;
        DrawTextW(
            hdc,
            text.as_ptr(),
            -1,
            &mut text_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP | DT_NOPREFIX,
        );

        SelectObject(hdc, previous_font);
        DeleteObject(font as _);
        DeleteObject(pen as _);
        DeleteObject(brush as _);
        GdiFlush();

        let source = std::slice::from_raw_parts(bits as *const u8, rgba.len());
        for y in 0..size {
            for x in 0..size {
                let i = ((y * size + x) * 4) as usize;
                let (b, g, r) = (source[i], source[i + 1], source[i + 2]);
                let mut alpha = 255u8;
                if style.round_corners
                    && !inside_round_rect(x as f32 + 0.5, y as f32 + 0.5, size as f32)
                {
                    alpha = 0;
                } else if transparent && (r, g, b) == background_color {
                    alpha = 0;
                }
                rgba[i] = r;
                rgba[i + 1] = g;
                rgba[i + 2] = b;
                rgba[i + 3] = alpha;
            }
        }

        SelectObject(hdc, previous_bitmap);
        DeleteObject(bitmap as _);
        DeleteDC(hdc);
    }

    IconPixels {
        rgba,
        width: size,
        height: size,
    }
}
