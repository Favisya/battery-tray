//! macOS and Linux: the number inside the battery, drawn with a bold system font.
//! fontdb finds the font, ab_glyph rasterizes it. Without any font the icon has no number.

use super::Rect;
use ab_glyph::{point, Font, FontVec, Glyph, OutlinedGlyph, PxScale, ScaleFont};
use fontdb::{Database, Family, Query, Weight};
use std::sync::OnceLock;

/// Preferred families, first match wins: macOS, Ubuntu, then the usual Linux defaults.
const FAMILIES: &[&str] = &[
    "Helvetica Neue",
    "Ubuntu",
    "Noto Sans",
    "DejaVu Sans",
    "Cantarell",
    "Liberation Sans",
    "Arial",
];

fn font() -> Option<&'static FontVec> {
    static FONT: OnceLock<Option<FontVec>> = OnceLock::new();
    FONT.get_or_init(load).as_ref()
}

fn load() -> Option<FontVec> {
    let mut db = Database::new();
    db.load_system_fonts();
    let families: Vec<Family> = FAMILIES
        .iter()
        .map(|name| Family::Name(name))
        .chain([Family::SansSerif])
        .collect();
    let query = Query {
        families: &families,
        weight: Weight::BOLD,
        ..Query::default()
    };
    let id = db
        .query(&query)
        .or_else(|| db.faces().next().map(|f| f.id))?;
    db.with_face_data(id, |data, index| {
        FontVec::try_from_vec_and_index(data.to_vec(), index).ok()
    })
    .flatten()
}

/// Coverage 0..1 of `text` centered in the battery body; all zeros when no font is available.
pub(super) fn text_mask(size: i32, text: &str, body: &Rect) -> Option<Vec<f32>> {
    let mut mask = vec![0.0f32; (size * size) as usize];
    let Some(font) = font() else {
        return Some(mask);
    };

    // Same size rule as the GDI version: em height relative to the body height.
    let body_h = body.y1 - body.y0;
    let em = if text.chars().count() >= 3 {
        body_h * 0.74
    } else {
        body_h * 0.95
    };
    let upem = font.units_per_em().unwrap_or(1000.0);
    let scale = PxScale::from(em * font.height_unscaled() / upem);

    // Lay out once at the origin to measure the ink, then again shifted to the body center.
    let measured = outline(font, scale, text, 0.0, 0.0);
    if measured.is_empty() {
        return Some(mask);
    }
    let (min_x, min_y, max_x, max_y) = measured.iter().fold(
        (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
        |(x0, y0, x1, y1), g| {
            let b = g.px_bounds();
            (
                x0.min(b.min.x),
                y0.min(b.min.y),
                x1.max(b.max.x),
                y1.max(b.max.y),
            )
        },
    );
    let dx = (body.x0 + body.x1) / 2.0 - (min_x + max_x) / 2.0;
    let dy = (body.y0 + body.y1) / 2.0 - (min_y + max_y) / 2.0;

    for glyph in outline(font, scale, text, dx, dy) {
        let b = glyph.px_bounds();
        glyph.draw(|gx, gy, coverage| {
            let x = b.min.x as i32 + gx as i32;
            let y = b.min.y as i32 + gy as i32;
            if (0..size).contains(&x) && (0..size).contains(&y) {
                let cell = &mut mask[(y * size + x) as usize];
                *cell = (*cell + coverage).min(1.0);
            }
        });
    }
    Some(mask)
}

/// Glyph outlines of `text` on a baseline at `y`, starting at `x`.
fn outline(font: &FontVec, scale: PxScale, text: &str, x: f32, y: f32) -> Vec<OutlinedGlyph> {
    let scaled = font.as_scaled(scale);
    let mut caret = x;
    let mut prev = None;
    let mut glyphs: Vec<Glyph> = Vec::new();
    for c in text.chars() {
        let id = scaled.glyph_id(c);
        if let Some(p) = prev {
            caret += scaled.kern(p, id);
        }
        glyphs.push(id.with_scale_and_position(scale, point(caret, y)));
        caret += scaled.h_advance(id);
        prev = Some(id);
    }
    glyphs
        .into_iter()
        .filter_map(|g| font.outline_glyph(g))
        .collect()
}
