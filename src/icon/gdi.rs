//! Windows: the number is drawn with GDI (Segoe UI), the pixels become an HICON.

use super::{render, Rect};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO, SM_CXSMICON};

/// `level` = None: empty battery with "–".
pub fn make(level: Option<u8>, charging: bool) -> Option<HICON> {
    let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()) }.max(16);
    let px = render(size, level, charging)?;
    unsafe { build_icon(size, &px) }
}

/// Renders `text` centered in the battery body with GDI; returns per-pixel coverage 0..1.
pub(super) fn text_mask(size: i32, text: &str, body: &Rect) -> Option<Vec<f32>> {
    unsafe {
        let hdc = CreateCompatibleDC(None);
        let (dib, bits) = dib(hdc, size)?;
        let old = SelectObject(hdc, dib.into());
        let body_h = body.y1 - body.y0;
        let height = if text.chars().count() >= 3 { body_h * 0.74 } else { body_h * 0.95 };
        let font = CreateFontW(
            -(height.round() as i32), 0, 0, 0, 800, 0, 0, 0,
            DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY,
            0, w!("Segoe UI"),
        );
        let old_font = SelectObject(hdc, font.into());
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0x00FF_FFFF));
        let mut wtext: Vec<u16> = text.encode_utf16().collect();
        let mut rc = RECT {
            left: body.x0.floor() as i32 - 1,
            top: body.y0.floor() as i32 - 1,
            right: body.x1.ceil() as i32 + 1,
            bottom: body.y1.ceil() as i32,
        };
        DrawTextW(hdc, &mut wtext, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        let _ = GdiFlush();
        let raw = std::slice::from_raw_parts(bits as *const u32, (size * size) as usize);
        let mask = raw
            .iter()
            .map(|p| ((p & 0xFF).max((p >> 8) & 0xFF).max((p >> 16) & 0xFF)) as f32 / 255.0)
            .collect();
        SelectObject(hdc, old_font);
        let _ = DeleteObject(font.into());
        SelectObject(hdc, old);
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(hdc);
        Some(mask)
    }
}

unsafe fn dib(hdc: HDC, size: i32) -> Option<(HBITMAP, *mut core::ffi::c_void)> {
    let mut bmi = BITMAPINFO::default();
    bmi.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: size,
        biHeight: -size,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let bmp = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
    Some((bmp, bits))
}

unsafe fn build_icon(size: i32, px: &[u32]) -> Option<HICON> {
    let hdc = CreateCompatibleDC(None);
    let (color, bits) = dib(hdc, size)?;
    std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, px.len());
    let mask = CreateBitmap(size, size, 1, 1, None);
    let info = ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
    let icon = CreateIconIndirect(&info).ok();
    let _ = DeleteObject(mask.into());
    let _ = DeleteObject(color.into());
    let _ = DeleteDC(hdc);
    icon
}
