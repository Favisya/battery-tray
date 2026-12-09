//! iPhone-style battery tray icon: rounded battery body with a nub, filled to the level,
//! percentage drawn inside (dark over the fill, light over the empty part).

use windows::core::w;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO, SM_CXSMICON};

type Rgb = (f32, f32, f32);

const WHITE: Rgb = (1.0, 1.0, 1.0);
const BLACK: Rgb = (0.0, 0.0, 0.0);
const RED: Rgb = (1.0, 0.27, 0.23); // iOS systemRed
const GREEN: Rgb = (0.20, 0.78, 0.35); // iOS systemGreen

/// `level` = None: empty battery with "–".
pub fn make(level: Option<u8>, charging: bool) -> Option<HICON> {
    let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()) }.max(16);
    let px = render(size, level, charging)?;
    unsafe { build_icon(size, &px) }
}

/// BGRA pixels (straight alpha) of a `size`×`size` icon.
pub fn render(size: i32, level: Option<u8>, charging: bool) -> Option<Vec<u32>> {
    render_styled(size, level, charging, false)
}

/// `app` = the exe/Start-menu icon: green fill on an opaque dark body, no number,
/// readable on both light and dark backgrounds.
fn render_styled(size: i32, level: Option<u8>, charging: bool, app: bool) -> Option<Vec<u32>> {
    let s = size as f32;
    let light_taskbar = light_theme();
    let base = if app { (0.30, 0.31, 0.34) } else if light_taskbar { BLACK } else { WHITE };
    let track_a = if app { 1.0 } else { 0.35 };
    let (fill, text_on_fill) = match level {
        _ if app => (GREEN, BLACK),
        _ if charging => (GREEN, BLACK),
        Some(l) if l <= 20 => (RED, WHITE),
        _ => (base, if light_taskbar { WHITE } else { BLACK }),
    };

    // Geometry (pixels, floats).
    let nub_w = (s * 0.09).max(1.5);
    let body = Rect { x0: 0.0, y0: s * 0.19, x1: s - nub_w - s * 0.04, y1: s * 0.81 };
    let r = (body.y1 - body.y0) * 0.32;
    let nub_h = (body.y1 - body.y0) * 0.40;
    let nub = Rect { x0: body.x1 + s * 0.04, y0: s / 2.0 - nub_h / 2.0, x1: s, y1: s / 2.0 + nub_h / 2.0 };
    let fill_x = body.x0 + (body.x1 - body.x0) * level.unwrap_or(0) as f32 / 100.0;

    let text = match level {
        Some(l) => l.to_string(),
        None => "–".to_string(),
    };
    let mask = if app { vec![0.0; (size * size) as usize] } else { text_mask(size, &text, &body)? };

    let mut px = vec![0u32; (size * size) as usize];
    const N: usize = 4; // 4x4 supersampling for smooth edges
    for y in 0..size {
        for x in 0..size {
            // premultiplied accumulation
            let (mut r_, mut g_, mut b_, mut a_) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for sy in 0..N {
                for sx in 0..N {
                    let fx = x as f32 + (sx as f32 + 0.5) / N as f32;
                    let fy = y as f32 + (sy as f32 + 0.5) / N as f32;
                    let (c, a) = if body.contains_rounded(fx, fy, r) {
                        if fx < fill_x { (fill, 1.0) } else { (base, track_a) }
                    } else if nub.contains_rounded(fx, fy, nub_w * 0.5) && fx > nub.x0 + nub_w * 0.3 {
                        (base, track_a)
                    } else {
                        continue;
                    };
                    r_ += c.0 * a;
                    g_ += c.1 * a;
                    b_ += c.2 * a;
                    a_ += a;
                }
            }
            let k = (N * N) as f32;
            let (mut r_, mut g_, mut b_, mut a_) = (r_ / k, g_ / k, b_ / k, a_ / k);

            // Text: dark over the filled part, light over the empty part.
            let t = mask[(y * size + x) as usize];
            if t > 0.0 {
                let tc = if (x as f32 + 0.5) < fill_x { text_on_fill } else { base };
                r_ = r_ * (1.0 - t) + tc.0 * t;
                g_ = g_ * (1.0 - t) + tc.1 * t;
                b_ = b_ * (1.0 - t) + tc.2 * t;
                a_ = a_ * (1.0 - t) + t;
            }

            // to straight alpha BGRA
            let (r8, g8, b8) = if a_ > 0.0 {
                ((r_ / a_ * 255.0) as u32, (g_ / a_ * 255.0) as u32, (b_ / a_ * 255.0) as u32)
            } else {
                (0, 0, 0)
            };
            let a8 = (a_ * 255.0).round() as u32;
            px[(y * size + x) as usize] = (a8.min(255) << 24) | (r8.min(255) << 16) | (g8.min(255) << 8) | b8.min(255);
        }
    }
    Some(px)
}

/// Dev preview: icons for several levels at several sizes, on the dark taskbar color, as a BMP.
pub fn preview(path: &str) {
    let cases: [(Option<u8>, bool); 7] =
        [(Some(100), false), (Some(92), false), (Some(57), false), (Some(35), false), (Some(15), false), (Some(64), true), (None, false)];
    let sizes = [16, 20, 24, 32, 64];
    let cell = 72;
    let (w, h) = (cell * cases.len() as i32, cell * sizes.len() as i32);
    let mut img = vec![0xFF20_2020u32; (w * h) as usize];
    for (row, &sz) in sizes.iter().enumerate() {
        for (col, &(l, c)) in cases.iter().enumerate() {
            let Some(px) = render(sz, l, c) else { continue };
            let (ox, oy) = (col as i32 * cell + (cell - sz) / 2, row as i32 * cell + (cell - sz) / 2);
            for y in 0..sz {
                for x in 0..sz {
                    let p = px[(y * sz + x) as usize];
                    let a = (p >> 24) as f32 / 255.0;
                    let bg = 0x20 as f32;
                    let ch = |sh: u32| ((((p >> sh) & 0xFF) as f32) * a + bg * (1.0 - a)) as u32;
                    img[((oy + y) * w + ox + x) as usize] = 0xFF00_0000 | (ch(16) << 16) | (ch(8) << 8) | ch(0);
                }
            }
        }
    }
    // 32-bit BMP, bottom-up
    let mut f = Vec::new();
    let data = (w * h * 4) as u32;
    f.extend_from_slice(b"BM");
    f.extend_from_slice(&(54 + data).to_le_bytes());
    f.extend_from_slice(&[0; 4]);
    f.extend_from_slice(&54u32.to_le_bytes());
    f.extend_from_slice(&40u32.to_le_bytes());
    f.extend_from_slice(&w.to_le_bytes());
    f.extend_from_slice(&h.to_le_bytes());
    f.extend_from_slice(&1u16.to_le_bytes());
    f.extend_from_slice(&32u16.to_le_bytes());
    f.extend_from_slice(&[0; 4]);
    f.extend_from_slice(&data.to_le_bytes());
    f.extend_from_slice(&[0; 16]);
    for y in (0..h).rev() {
        for x in 0..w {
            f.extend_from_slice(&img[(y * w + x) as usize].to_le_bytes());
        }
    }
    let _ = std::fs::write(path, f);
}

/// Dev tool: one icon as a 32-bit BMP with alpha (top-down rows stored bottom-up).
pub fn render_bmp(path: &str, size: i32, level: Option<u8>, charging: bool) {
    let Some(px) = render(size, level, charging) else { return };
    let mut f = Vec::new();
    let data = (size * size * 4) as u32;
    f.extend_from_slice(b"BM");
    f.extend_from_slice(&(54 + data).to_le_bytes());
    f.extend_from_slice(&[0; 4]);
    f.extend_from_slice(&54u32.to_le_bytes());
    f.extend_from_slice(&40u32.to_le_bytes());
    f.extend_from_slice(&size.to_le_bytes());
    f.extend_from_slice(&size.to_le_bytes());
    f.extend_from_slice(&1u16.to_le_bytes());
    f.extend_from_slice(&32u16.to_le_bytes());
    f.extend_from_slice(&[0; 4]);
    f.extend_from_slice(&data.to_le_bytes());
    f.extend_from_slice(&[0; 16]);
    for y in (0..size).rev() {
        for x in 0..size {
            f.extend_from_slice(&px[(y * size + x) as usize].to_le_bytes());
        }
    }
    let _ = std::fs::write(path, f);
}

/// Dev tool: write the app icon (battery at 80%) as a multi-size .ico for the exe resource.
pub fn write_ico(path: &str) {
    let sizes = [16i32, 20, 24, 32, 40, 48, 64, 128, 256];
    let images: Vec<(i32, Vec<u8>)> = sizes
        .iter()
        .filter_map(|&s| render_styled(s, Some(70), false, true).map(|px| (s, ico_bmp(s, &px))))
        .collect();
    let mut f = Vec::new();
    f.extend_from_slice(&[0, 0, 1, 0]);
    f.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (s, data) in &images {
        let b = if *s >= 256 { 0 } else { *s as u8 };
        f.extend_from_slice(&[b, b, 0, 0]);
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&32u16.to_le_bytes());
        f.extend_from_slice(&(data.len() as u32).to_le_bytes());
        f.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &images {
        f.extend_from_slice(data);
    }
    let _ = std::fs::write(path, f);
}

/// One ICO entry in BMP form: BITMAPINFOHEADER (double height), bottom-up BGRA, empty AND mask.
fn ico_bmp(s: i32, px: &[u32]) -> Vec<u8> {
    let mut d = Vec::new();
    let mask_row = (((s + 31) / 32) * 4) as usize;
    d.extend_from_slice(&40u32.to_le_bytes());
    d.extend_from_slice(&s.to_le_bytes());
    d.extend_from_slice(&(s * 2).to_le_bytes());
    d.extend_from_slice(&1u16.to_le_bytes());
    d.extend_from_slice(&32u16.to_le_bytes());
    d.extend_from_slice(&[0; 4]);
    d.extend_from_slice(&((s * s * 4) as u32 + (mask_row * s as usize) as u32).to_le_bytes());
    d.extend_from_slice(&[0; 16]);
    for y in (0..s).rev() {
        for x in 0..s {
            d.extend_from_slice(&px[(y * s + x) as usize].to_le_bytes());
        }
    }
    d.extend(std::iter::repeat(0u8).take(mask_row * s as usize));
    d
}

struct Rect {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl Rect {
    fn contains_rounded(&self, x: f32, y: f32, r: f32) -> bool {
        if x < self.x0 || x > self.x1 || y < self.y0 || y > self.y1 {
            return false;
        }
        let cx = x.clamp(self.x0 + r, self.x1 - r);
        let cy = y.clamp(self.y0 + r, self.y1 - r);
        (x - cx).powi(2) + (y - cy).powi(2) <= r * r
    }
}

fn light_theme() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    winreg::RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
        .map(|v| v == 1)
        .unwrap_or(false)
}

/// Renders `text` centered in the battery body with GDI; returns per-pixel coverage 0..1.
fn text_mask(size: i32, text: &str, body: &Rect) -> Option<Vec<f32>> {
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
