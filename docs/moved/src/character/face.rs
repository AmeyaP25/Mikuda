//! Mikuda's face: which eyes go with which mood, where the head is, and the
//! jumping dots. It needs three shape helpers, described in
//! character-and-bar.md: `fill`, `line` and `round`.
use cosmic_text::Color;
use tiny_skia::{Path, PathBuilder, Pixmap};

use super::{
    art::{self, Tint},
    shapes::{fill, line, round},
};

const PUPIL: Color = Color::rgb(16, 26, 40);
const SHINE: Color = Color::rgba(150, 178, 214, 235);

/// What Mikuda is doing, as the face and bar show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Idle,
    Listening,
    Editing,
    Thinking,
    Working,
    Asking,
    Paused,
    Error,
    Done,
    Stopped,
}

/// The moving parts of the face.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Face {
    /// Where the eyes look, in small steps from the middle.
    pub look: (i8, i8),
    pub blink: bool,
    /// How much bigger or smaller the head is, in thousandths.
    pub grow: i16,
    /// The head floating up and down, in half points.
    pub bob: i8,
    /// How far the cloud has turned, in tenths of a degree.
    pub turn: u16,
    /// Where the jumping dots are in their round, in thousandths.
    pub beat: u16,
    /// The whole character, while it pops up for the first time.
    pub appear: i16,
}
fn points(points: &[(f32, f32)]) -> Option<Path> {
    let mut path = PathBuilder::new();
    let (first, rest) = points.split_first()?;
    path.move_to(first.0, first.1);
    for point in rest {
        path.line_to(point.0, point.1);
    }
    path.finish()
}

/// A rectangle with round corners. `bend` is how far the corners are pulled.
/// Draw the cloud and head. `at` is the middle of the cloud, `width` its width,
/// and `s` is pixels to a point.
pub fn character(pixels: &mut Pixmap, at: (f32, f32), width: f32, mood: Mood, face: Face, s: f32) {
    let appear = 1. + f32::from(face.appear) / 1000.;
    let grow = appear + f32::from(face.grow) / 1000.;
    // The cloud stays here. Only the head moves about on it.
    let centre = at;
    let tint = match mood {
        Mood::Paused | Mood::Asking => Tint::Amber,
        Mood::Error => Tint::Red,
        Mood::Done => Tint::Green,
        Mood::Stopped => Tint::Grey,
        _ => Tint::Blue,
    };
    let Some(layers) = art::layers(width, tint) else {
        return;
    };
    // The head leans towards what it looks at, ahead of the cloud behind it.
    let look = (f32::from(face.look.0) * s, f32::from(face.look.1) * s);
    let head = (
        centre.0 + look.0 * 0.9,
        centre.1 + look.1 * 0.9 + f32::from(face.bob) * 0.5 * s,
    );
    let turn = f32::from(face.turn) / 10.;
    art::place(pixels, &layers.cloud, centre, appear, turn);
    art::place(pixels, &layers.head, head, grow, 0.);
    eyes(
        pixels,
        (head.0 + look.0 * 0.6, head.1 + look.1 * 0.6),
        mood,
        face.blink,
        width / art::BOX * grow,
    );
}

/// `k` is pixels to a unit of the picture the body is measured in.
fn eyes(pixels: &mut Pixmap, head: (f32, f32), mood: Mood, blink: bool, k: f32) {
    let middle = head.1 - 20. * k;
    // The shapes are drawn on a head 88 wide.
    let s = k * 6.4;
    for (side, ex) in [(-1., head.0 - 90. * k), (1., head.0 + 90. * k)] {
        // Eyes are (width, height) capsules around `ex` and `middle`.
        let capsule = |pixels: &mut Pixmap, width: f32, height: f32, lift: f32| {
            fill(
                pixels,
                round(
                    ex - width * s / 2.,
                    middle - height * s / 2. + lift * s,
                    width * s,
                    height * s,
                    width * s / 2.,
                ),
                PUPIL,
            );
            // The light in the eye.
            if height > 12. {
                fill(
                    pixels,
                    round(
                        ex - width * s * 0.27,
                        middle - height * s * 0.38 + lift * s,
                        width * s * 0.26,
                        height * s * 0.27,
                        width * s * 0.13,
                    ),
                    SHINE,
                );
            }
        };
        let arc = |pixels: &mut Pixmap, ends: f32, tip: f32| {
            line(
                pixels,
                points(&[
                    (ex - 7. * s, middle + ends * s),
                    (ex, middle + tip * s),
                    (ex + 7. * s, middle + ends * s),
                ]),
                PUPIL,
                5. * s,
            );
        };
        match mood {
            _ if blink => capsule(pixels, 11., 4., 0.),
            Mood::Done => arc(pixels, 3., -5.),
            Mood::Asking => capsule(pixels, 15., 21., 0.),
            Mood::Working => capsule(pixels, 11., 18., 1.),
            Mood::Thinking => capsule(pixels, 11., 20., -6.),
            Mood::Paused | Mood::Stopped => capsule(pixels, 12., 9., 2.),
            // Brows that droop to the outside.
            Mood::Error => line(
                pixels,
                points(&[
                    (ex - 6. * s * side, middle - 3. * s),
                    (ex + 6. * s * side, middle + 4. * s),
                ]),
                PUPIL,
                6. * s,
            ),
            Mood::Idle | Mood::Listening | Mood::Editing => capsule(pixels, 11., 25., 0.),
        }
    }
}

/// The character alone at `size` pixels, for the program's icon.
#[cfg(test)]
pub fn portrait(size: u32) -> Option<Pixmap> {
    let mut pixels = Pixmap::new(size, size)?;
    let width = size as f32 * 0.98;
    let layers = art::layers(width, Tint::Blue)?;
    let centre = (size as f32 / 2., size as f32 / 2.);
    art::place(&mut pixels, &layers.cloud, centre, 1., 0.);
    art::place(&mut pixels, &layers.head, centre, 1., 0.);
    // Small icons need bigger eyes to read.
    let eye = if size < 48 { 1.25 } else { 1. };
    eyes(
        &mut pixels,
        centre,
        Mood::Idle,
        false,
        width / art::BOX * eye,
    );
    Some(pixels)
}

/// Three dots that jump one after another, for thinking. `at` is the middle of
/// the first at rest.
pub fn jumping(pixels: &mut Pixmap, at: (f32, f32), beat: u16, gap: f32, color: Color) {
    for dot in 0..3_u8 {
        let turn = (f32::from(beat) / 1000. - f32::from(dot) * 0.16).rem_euclid(1.);
        // Up and down in the first half of its turn, then it waits.
        let height = (turn * std::f32::consts::TAU).sin().max(0.);
        let (x, y) = (at.0 + f32::from(dot) * gap, at.1 - height * gap * 0.85);
        fill(pixels, PathBuilder::from_circle(x, y, gap * 0.3), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Write the program's icon again after the art changes.
    #[test]
    #[ignore]
    fn write_icons() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
        let images: Vec<(u32, Vec<u8>)> = [16, 24, 32, 48, 64, 128, 256]
            .into_iter()
            .map(|size| (size, portrait(size).unwrap().encode_png().unwrap()))
            .collect();
        // An .ico is a table of pictures, then the pictures.
        let mut ico = vec![0, 0, 1, 0, images.len() as u8, 0];
        let mut at = 6 + 16 * images.len() as u32;
        for (size, png) in &images {
            let side = if *size == 256 { 0 } else { *size as u8 };
            ico.extend([side, side, 0, 0, 1, 0, 32, 0]);
            ico.extend((png.len() as u32).to_le_bytes());
            ico.extend(at.to_le_bytes());
            at += png.len() as u32;
        }
        images.iter().for_each(|(_, png)| ico.extend(png));
        std::fs::write(format!("{folder}/mikuda.ico"), ico).unwrap();
        std::fs::write(format!("{folder}/mikuda.png"), &images[4].1).unwrap();
    }
}
