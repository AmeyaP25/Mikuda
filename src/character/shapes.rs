//! Filling, outlining and round boxes, with smooth edges.

use cosmic_text::Color;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

fn paint(color: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.r(), color.g(), color.b(), color.a());
    paint.anti_alias = true;
    paint
}

pub fn fill(pixels: &mut Pixmap, path: Option<Path>, color: Color) {
    if let Some(path) = path {
        pixels.fill_path(
            &path,
            &paint(color),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

/// A line along a path, with round ends and corners.
pub fn line(pixels: &mut Pixmap, path: Option<Path>, color: Color, width: f32) {
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    if let Some(path) = path {
        pixels.stroke_path(&path, &paint(color), &stroke, Transform::identity(), None);
    }
}

/// A box with round corners. Nothing if it has no width or height.
pub fn round(x: f32, y: f32, width: f32, height: f32, corner: f32) -> Option<Path> {
    let area = Rect::from_xywh(x, y, width, height)?;
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let r = corner.clamp(0.0, width.min(height) / 2.0);
    if r == 0.0 {
        return Some(PathBuilder::from_rect(area));
    }
    // How far the handles reach for a quarter circle.
    let k = r * (1.0 - 0.552_284_8);
    let (right, bottom) = (x + width, y + height);
    let mut path = PathBuilder::new();
    path.move_to(x + r, y);
    path.line_to(right - r, y);
    path.cubic_to(right - k, y, right, y + k, right, y + r);
    path.line_to(right, bottom - r);
    path.cubic_to(right, bottom - k, right - k, bottom, right - r, bottom);
    path.line_to(x + r, bottom);
    path.cubic_to(x + k, bottom, x, bottom - k, x, bottom - r);
    path.line_to(x, y + r);
    path.cubic_to(x, y + k, x + k, y, x + r, y);
    path.close();
    path.finish()
}
