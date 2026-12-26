//! Draws small windows in software. The shared painter needs a graphics device, which costs 50 MB for as long as the process
//! lives (docs/decisions/0036-tabs-in-software.md).

use std::cell::OnceCell;

use mochi_core::config::FONT;
use mochi_core::geometry::Rect;
use mochi_glaze::Rgba;
use mochi_ui::{DrawOp, Font, RectF};
use mochi_windows::toplevel::WindowId;
use windows::Win32::Foundation::{COLORREF, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_GAMMA_2_2, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory,
    ID2D1DCRenderTarget, ID2D1Factory,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory5, IDWriteFontCollection, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC, HGDIOBJ, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, ULW_ALPHA, UpdateLayeredWindow, WS_EX_LAYERED, WS_EX_NOACTIVATE,
};
use windows::core::{HSTRING, Interface, w};
use windows_numerics::Vector2;

use crate::state::hwnd;

/// Mochi's text font, which the shared crate has for itself only.
const FILES: [&[u8]; 2] = [
    include_bytes!("../../mochi/assets/fonts/NunitoSans-Regular.ttf"),
    include_bytes!("../../mochi/assets/fonts/NunitoSans-SemiBold.ttf"),
];

pub struct Painter {
    target: ID2D1DCRenderTarget,
    text: IDWriteFactory5,
    _factory: ID2D1Factory,
}

/// Has a window without a surface of its own be one that `Painter::show` can show, and that never takes the keyboard.
pub fn prepare(window: WindowId) {
    let hwnd = hwnd(window);
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) | (WS_EX_LAYERED | WS_EX_NOACTIVATE).0 as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
    }
}

impl Painter {
    pub fn new() -> crate::Result<Self> {
        let factory: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            ..Default::default()
        };
        let target = unsafe { factory.CreateDCRenderTarget(&properties)? };
        let text: IDWriteFactory5 = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        Ok(Self { target, text, _factory: factory })
    }

    /// Puts a prepared window at `place`, pixels, with `ops` in it, DIPs. Both change at once. Of the operations it knows fills,
    /// strokes, text in one font and light; the others are left out.
    pub fn show(&self, window: WindowId, place: Rect, ops: &[DrawOp], scale: f32) -> crate::Result<()> {
        let canvas = Canvas::new(place.width.max(1), place.height.max(1))?;
        self.paint(&canvas, ops, scale)?;
        let (at, size) = (POINT { x: place.x, y: place.y }, SIZE { cx: canvas.width, cy: canvas.height });
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        unsafe {
            UpdateLayeredWindow(
                hwnd(window),
                None,
                Some(&at),
                Some(&size),
                Some(canvas.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }

    fn paint(&self, canvas: &Canvas, ops: &[DrawOp], scale: f32) -> crate::Result<()> {
        let target = &self.target;
        let whole = RECT { right: canvas.width, bottom: canvas.height, ..Default::default() };
        unsafe {
            target.BindDC(canvas.dc, &whole)?;
            target.SetDpi(96.0 * scale, 96.0 * scale);
            // On transparent ground ClearType would leave coloured fringes.
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            target.BeginDraw();
            target.Clear(None);
        }
        let drawn = ops.iter().try_for_each(|op| self.draw(op));
        let ended = unsafe { target.EndDraw(None, None) };
        drawn.and(ended)
    }

    fn draw(&self, op: &DrawOp) -> crate::Result<()> {
        let target = &self.target;
        match op {
            DrawOp::Fill { rect, radius, colour: fill } => unsafe {
                let brush = target.CreateSolidColorBrush(&colour(*fill), None)?;
                target.FillRoundedRectangle(&rounded(*rect, *radius), &brush);
            },
            DrawOp::Stroke { rect, radius, colour: stroke, width } => unsafe {
                let brush = target.CreateSolidColorBrush(&colour(*stroke), None)?;
                target.DrawRoundedRectangle(&rounded(*rect, *radius), &brush, *width, None);
            },
            DrawOp::Text { rect, text, font, colour: ink, centre } if rect.w > 0.0 => {
                let format = self.format(font)?;
                let align = if *centre { DWRITE_TEXT_ALIGNMENT_CENTER } else { DWRITE_TEXT_ALIGNMENT_LEADING };
                let wide: Vec<u16> = text.encode_utf16().collect();
                unsafe {
                    format.SetTextAlignment(align)?;
                    let layout = self.text.CreateTextLayout(&wide, &format, rect.w, rect.h.max(0.0))?;
                    let brush = target.CreateSolidColorBrush(&colour(*ink), None)?;
                    let at = Vector2 { X: rect.x, Y: rect.y };
                    target.DrawTextLayout(at, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
                }
            }
            DrawOp::Glow { rect, colour: light, within } => {
                // The same steps as the shared painter's.
                let stop = |position, share: f32| {
                    let alpha = (f32::from(light.a) * share).round() as u8;
                    D2D1_GRADIENT_STOP { position, color: colour(light.with_alpha(alpha)) }
                };
                let stops = [stop(0.0, 1.0), stop(0.35, 0.62), stop(0.7, 0.18), stop(1.0, 0.0)];
                let place = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: Vector2 { X: rect.x + rect.w / 2.0, Y: rect.y + rect.h / 2.0 },
                    gradientOriginOffset: Vector2::default(),
                    radiusX: rect.w / 2.0,
                    radiusY: rect.h / 2.0,
                };
                let (area, radius) = within.unwrap_or((*rect, 0.0));
                unsafe {
                    let stops = target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                    let brush = target.CreateRadialGradientBrush(&place, None, &stops)?;
                    target.FillRoundedRectangle(&rounded(area, radius), &brush);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// One line, in the middle of its height, that ends in "…" where it does not fit.
    fn format(&self, font: &Font) -> crate::Result<IDWriteTextFormat> {
        let weight = if font.bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        let is_own = FONT.eq_ignore_ascii_case(&font.family);
        // Read once: Windows keeps them for as long as the process lives. Without them its own font does.
        thread_local!(static OWN: OnceCell<Option<IDWriteFontCollection>> = const { OnceCell::new() });
        let fonts = is_own.then(|| OWN.with(|own| own.get_or_init(|| own_font(&self.text).ok()).clone())).flatten();
        let family = if is_own && fonts.is_none() { "Segoe UI Variable Text" } else { font.family.as_str() };
        let (stretch, style) = (DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL);
        unsafe {
            let family = HSTRING::from(family);
            let format =
                self.text.CreateTextFormat(&family, fonts.as_ref(), weight, style, stretch, font.size, w!(""))?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
            format.SetTrimming(&trimming, &self.text.CreateEllipsisTrimmingSign(&format)?)?;
            Ok(format)
        }
    }
}

fn own_font(text: &IDWriteFactory5) -> crate::Result<IDWriteFontCollection> {
    unsafe {
        let loader = text.CreateInMemoryFontFileLoader()?;
        text.RegisterFontFileLoader(&loader)?;
        let set = text.CreateFontSetBuilder()?;
        for data in FILES {
            // Without an owner Windows copies the data.
            // SAFETY: the pointer and length are those of a static slice.
            let file = loader.CreateInMemoryFontFileReference(text, data.as_ptr().cast(), data.len() as u32, None)?;
            set.AddFontFile(&file)?;
        }
        text.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?.cast()
    }
}

/// Pixels to draw into, gone with it.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    width: i32,
    height: i32,
}

impl Canvas {
    fn new(width: i32, height: i32) -> crate::Result<Self> {
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // From the top down.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        unsafe {
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let dc = CreateCompatibleDC(None);
            let before = SelectObject(dc, bitmap.into());
            Ok(Self { dc, bitmap, before, width, height })
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

fn colour(c: Rgba) -> D2D1_COLOR_F {
    let part = |value: u8| f32::from(value) / 255.0;
    D2D1_COLOR_F { r: part(c.r), g: part(c.g), b: part(c.b), a: part(c.a) }
}

fn rounded(rect: RectF, radius: f32) -> D2D1_ROUNDED_RECT {
    let rect = D2D_RECT_F { left: rect.x, top: rect.y, right: rect.x + rect.w, bottom: rect.y + rect.h };
    D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }
}
