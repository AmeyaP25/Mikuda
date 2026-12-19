//! What the fun faces put on: headphones, sunglasses, pink cheeks, floating
//! notes and Z's. Lengths are in the units of `art`, from the middle of the
//! head, and `k` is pixels to a unit.
use cosmic_text::Color;
use tiny_skia::{PathBuilder, Pixmap};

use super::shapes::{fill, line, round};

const BAND: Color = Color::rgb(44, 50, 74);
const CUP: Color = Color::rgb(255, 96, 150);
const CUSHION: Color = Color::rgb(44, 50, 74);
const LENS: Color = Color::rgb(18, 22, 34);
const GLINT: Color = Color::rgba(255, 255, 255, 150);
const CHEEK: Color = Color::rgba(255, 120, 150, 120);
const NOTE: Color = Color::rgb(255, 255, 255);
const NOTE_EDGE: Color = Color::rgba(20, 60, 140, 170);
const ZED: Color = Color::rgb(255, 255, 255);

/// The band over the head and a cup on each ear.
pub fn headphones(pixels: &mut Pixmap, head: (f32, f32), k: f32) {
    let at = |x: f32, y: f32| (head.0 + x * k, head.1 + y * k);
    let mut band = PathBuilder::new();
    let (start, one, two, end) = (
        at(-404., -40.),
        at(-404., -470.),
        at(404., -470.),
        at(404., -40.),
    );
    band.move_to(start.0, start.1);
    band.cubic_to(one.0, one.1, two.0, two.1, end.0, end.1);
    line(pixels, band.finish(), BAND, 52. * k);
    for side in [-1., 1.] {
        let (x, y) = at(side * 412., 20.);
        let (width, height) = (150. * k, 290. * k);
        fill(
            pixels,
            round(x - width / 2., y - height / 2., width, height, width * 0.45),
            CUP,
        );
        // The soft part against the head.
        let (cx, _) = at(side * 360., 0.);
        let (width, height) = (54. * k, 230. * k);
        fill(
            pixels,
            round(cx - width / 2., y - height / 2., width, height, width / 2.),
            CUSHION,
        );
        // A little shine on the cup.
        let (gx, gy) = at(side * 412. - 30., -70.);
        fill(
            pixels,
            round(gx - 14. * k, gy - 40. * k, 28. * k, 80. * k, 14. * k),
            GLINT,
        );
    }
}

/// Black glasses over the eyes. `eyes` is the middle between them.
pub fn sunglasses(pixels: &mut Pixmap, eyes: (f32, f32), k: f32) {
    let at = |x: f32, y: f32| (eyes.0 + x * k, eyes.1 + y * k);
    for side in [-1., 1.] {
        let (x, y) = at(side * 118., 0.);
        let (width, height) = (200., 150.);
        let mut lens = PathBuilder::new();
        // Flat on top, round below.
        let (left, top) = (x - width / 2. * k, y - height / 2. * k);
        let (right, bottom) = (left + width * k, top + height * k);
        lens.move_to(left, top);
        lens.line_to(right, top);
        lens.cubic_to(right, bottom - 20. * k, right - 40. * k, bottom, x, bottom);
        lens.cubic_to(left + 40. * k, bottom, left, bottom - 20. * k, left, top);
        lens.close();
        fill(pixels, lens.finish(), LENS);
        let mut glint = PathBuilder::new();
        let (a, b) = (at(side * 118. - 60., -40.), at(side * 118. - 20., 30.));
        glint.move_to(a.0, a.1);
        glint.line_to(b.0, b.1);
        line(pixels, glint.finish(), GLINT, 18. * k);
    }
    let mut bridge = PathBuilder::new();
    let (a, b) = (at(-30., -60.), at(30., -60.));
    bridge.move_to(a.0, a.1);
    bridge.line_to(b.0, b.1);
    line(pixels, bridge.finish(), LENS, 34. * k);
    // The arms going back to the ears.
    for side in [-1., 1.] {
        let mut arm = PathBuilder::new();
        let (a, b) = (at(side * 210., -60.), at(side * 330., -50.));
        arm.move_to(a.0, a.1);
        arm.line_to(b.0, b.1);
        line(pixels, arm.finish(), LENS, 26. * k);
    }
}

/// Pink cheeks below the eyes. `eyes` is the middle between them.
pub fn cheeks(pixels: &mut Pixmap, eyes: (f32, f32), k: f32) {
    for side in [-1., 1.] {
        let (x, y) = (eyes.0 + side * 190. * k, eyes.1 + 120. * k);
        let (width, height) = (110. * k, 64. * k);
        fill(
            pixels,
            round(x - width / 2., y - height / 2., width, height, height / 2.),
            CHEEK,
        );
    }
}

/// Where a floating thing is, `turn` (0 to 1) through its way up, and how
/// solid: it fades in, then out.
fn rising(from: (f32, f32), to: (f32, f32), turn: f32) -> ((f32, f32), f32) {
    let place = (
        from.0 + (to.0 - from.0) * turn,
        from.1 + (to.1 - from.1) * turn,
    );
    let solid = (turn * 5.).min(1.) * ((1. - turn) * 3.).min(1.);
    (place, solid)
}

fn faded(color: Color, solid: f32) -> Color {
    let alpha = (f32::from(color.a()) * solid.clamp(0., 1.)) as u8;
    Color::rgba(color.r(), color.g(), color.b(), alpha)
}

/// One note: a round head with a stem and a flag.
fn note(pixels: &mut Pixmap, at: (f32, f32), size: f32, solid: f32) {
    for (color, grow) in [(NOTE_EDGE, size * 0.12), (NOTE, 0.)] {
        let color = faded(color, solid);
        let (rx, ry) = (size * 0.34 + grow, size * 0.26 + grow);
        fill(
            pixels,
            round(at.0 - rx, at.1 - ry, rx * 2., ry * 2., ry),
            color,
        );
        let top = (at.0 + size * 0.28, at.1 - size * 1.05);
        let mut stem = PathBuilder::new();
        stem.move_to(at.0 + size * 0.28, at.1);
        stem.line_to(top.0, top.1);
        stem.quad_to(
            top.0 + size * 0.5,
            top.1 + size * 0.2,
            top.0 + size * 0.45,
            top.1 + size * 0.6,
        );
        line(pixels, stem.finish(), color, size * 0.16 + grow * 2.);
    }
}

/// Two notes floating up beside the head, one after the other. `beat` is
/// where they are in their round, in thousandths.
pub fn notes(pixels: &mut Pixmap, head: (f32, f32), k: f32, beat: u16) {
    let beat = f32::from(beat) / 1000.;
    for (side, offset) in [(1., 0.), (-1., 0.5)] {
        let turn = (beat + offset).rem_euclid(1.);
        let from = (head.0 + side * 470. * k, head.1 - 160. * k);
        let to = (head.0 + side * 560. * k, head.1 - 500. * k);
        let (at, solid) = rising(from, to, turn);
        note(pixels, at, 150. * k, solid);
    }
}

/// One Z, drawn as three strokes.
fn zed(pixels: &mut Pixmap, at: (f32, f32), size: f32, solid: f32) {
    let half = size / 2.;
    for (color, width) in [(NOTE_EDGE, size * 0.34), (ZED, size * 0.18)] {
        let mut path = PathBuilder::new();
        path.move_to(at.0 - half, at.1 - half);
        path.line_to(at.0 + half, at.1 - half);
        path.line_to(at.0 - half, at.1 + half);
        path.line_to(at.0 + half, at.1 + half);
        line(pixels, path.finish(), faded(color, solid), width);
    }
}

/// Z's floating up from beside the head, growing as they go.
pub fn zeds(pixels: &mut Pixmap, head: (f32, f32), k: f32, beat: u16) {
    let beat = f32::from(beat) / 1000.;
    for offset in [0., 0.5] {
        let turn = (beat + offset).rem_euclid(1.);
        let from = (head.0 + 300. * k, head.1 - 260. * k);
        let to = (head.0 + 520. * k, head.1 - 560. * k);
        let (at, solid) = rising(from, to, turn);
        zed(pixels, at, (70. + 90. * turn) * k, solid);
    }
}
