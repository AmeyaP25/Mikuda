//! Exact colours and sizes from a picture of the screen, worked out here and
//! not guessed by a model: for copying a design. Everything is in real pixels.

use std::collections::HashMap;

use crate::{
    act::Point,
    screen::{Picture, Rect},
};

/// Most things measured at once.
pub const SPOTS_AT_MOST: usize = 40;
/// Most colours told for one area.
const COLOURS: usize = 6;
/// How far one colour may be off and still count as the same, for each part.
const SAME: u8 = 20;
/// A pixel this far from the background is something drawn on it.
const DRAWN: u8 = 48;
/// Bigger areas only give their colours.
const BOX_AT_MOST: i64 = 1_500_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// The colour there, and how thick the thing there is.
    At(Point),
    /// The colours of an area, and the size of what is drawn in it.
    Area(Point, Point),
}

impl Spot {
    /// "0.5 0.3", or "0.1 0.2 0.4 0.5" for an area.
    pub fn read(words: &str) -> Result<Self, String> {
        let numbers: Option<Vec<f32>> = words
            .split_whitespace()
            .map(|word| word.parse().ok())
            .collect();
        match numbers.as_deref() {
            Some(all) if !all.iter().all(|n| (0.0..=1.0).contains(n)) => {
                Err("A point must be between 0 and 1.".into())
            }
            Some([x, y]) => Ok(Self::At((*x, *y))),
            Some([x, y, to_x, to_y]) if x < to_x && y < to_y => {
                Ok(Self::Area((*x, *y), (*to_x, *to_y)))
            }
            _ => Err("Measure takes \"x y\" for a point, or \"x y to_x to_y\" for an area.".into()),
        }
    }
}

type Colour = [u8; 3];

/// The picture is blue, green, red and one more.
fn colour(picture: &Picture, x: i32, y: i32) -> Colour {
    let at = (y as usize * picture.width as usize + x as usize) * 4;
    let p = &picture.pixels[at..at + 3];
    [p[2], p[1], p[0]]
}

fn apart(a: Colour, b: Colour) -> u8 {
    a.iter()
        .zip(b)
        .map(|(a, b)| a.abs_diff(b))
        .max()
        .unwrap_or(0)
}

fn hex(colour: Colour) -> String {
    format!("{:02X}{:02X}{:02X}", colour[0], colour[1], colour[2])
}

fn place(picture: &Picture, at: Point) -> (i32, i32) {
    let along = |part: f32, size: i32| ((part * size as f32) as i32).clamp(0, size - 1);
    (along(at.0, picture.width), along(at.1, picture.height))
}

/// What each spot is, one line for each.
pub fn tell(picture: &Picture, spots: &[Spot]) -> String {
    if picture.width < 1 || picture.height < 1 {
        return "There was nothing to measure.".into();
    }
    let lines: Vec<String> = spots
        .iter()
        .map(|spot| match *spot {
            Spot::At(at) => format!("- {} {}: {}", at.0, at.1, point(picture, at)),
            Spot::Area(from, to) => format!(
                "- {} {} {} {}: {}",
                from.0,
                from.1,
                to.0,
                to.1,
                area(picture, from, to)
            ),
        })
        .collect();
    lines.join("\n")
}

fn point(picture: &Picture, at: Point) -> String {
    let (x, y) = place(picture, at);
    let here = colour(picture, x, y);
    // How many pixels in a row look the same, through this one.
    let run = |dx: i32, dy: i32| -> i32 {
        let one_way = |sign: i32| {
            (1..)
                .take_while(|step| {
                    let (x, y) = (x + dx * sign * step, y + dy * sign * step);
                    x >= 0
                        && y >= 0
                        && x < picture.width
                        && y < picture.height
                        && apart(colour(picture, x, y), here) <= SAME
                })
                .count() as i32
        };
        1 + one_way(1) + one_way(-1)
    };
    let (across, down) = (run(1, 0), run(0, 1));
    let slanted = run(1, 1).min(run(1, -1)) as f32 * std::f32::consts::SQRT_2;
    let thick = (across.min(down) as f32).min(slanted).round();
    format!(
        "colour {}, {across} px across, {down} px down, {thick} px thick",
        hex(here)
    )
}

fn area(picture: &Picture, from: Point, to: Point) -> String {
    let (left, top) = place(picture, from);
    let (right, bottom) = place(picture, to);
    let whole = Rect {
        x: left,
        y: top,
        width: right - left + 1,
        height: bottom - top + 1,
    };
    let found = colours(picture, whole);
    let Some((back, _)) = found.first() else {
        return "nothing".into();
    };
    let named: Vec<String> = found
        .iter()
        .map(|(colour, share)| format!("{} {share:.0}%", hex(*colour)))
        .collect();
    let mut said = format!("colours {}", named.join(", "));
    if i64::from(whole.width) * i64::from(whole.height) <= BOX_AT_MOST
        && let Some((drawn, thick)) = drawn(picture, whole, *back)
    {
        let part = |n: i32, size: i32| n as f32 / size as f32;
        said += &format!(
            "; on {} something {} px wide and {} px high, from {:.3} {:.3} to {:.3} {:.3}, its \
             lines about {thick} px thick",
            hex(*back),
            drawn.width,
            drawn.height,
            part(drawn.x, picture.width),
            part(drawn.y, picture.height),
            part(drawn.x + drawn.width, picture.width),
            part(drawn.y + drawn.height, picture.height),
        );
    }
    said
}

/// The main colours and their share, the biggest first. Soft edges, which mix
/// two colours, are joined to the nearest bigger one or left out.
fn colours(picture: &Picture, area: Rect) -> Vec<(Colour, f32)> {
    let all = i64::from(area.width) * i64::from(area.height);
    // A big area is counted every few pixels.
    let step = ((all / 400_000) as f64).sqrt().ceil().max(1.0) as usize;
    let mut counts: HashMap<Colour, u32> = HashMap::new();
    let mut total = 0_u32;
    for y in (area.y..area.y + area.height).step_by(step) {
        for x in (area.x..area.x + area.width).step_by(step) {
            *counts.entry(colour(picture, x, y)).or_default() += 1;
            total += 1;
        }
    }
    let mut counts: Vec<(Colour, u32)> = counts.into_iter().collect();
    counts.sort_by_key(|(colour, count)| (std::cmp::Reverse(*count), *colour));
    let mut main: Vec<(Colour, u32)> = Vec::new();
    for (colour, count) in counts {
        let like = main
            .iter()
            .position(|(other, _)| apart(*other, colour) <= SAME / 2);
        match like {
            Some(at) => main[at].1 += count,
            // Enough to tell; a photo has thousands.
            None if main.len() < 64 => main.push((colour, count)),
            None => {}
        }
    }
    main.sort_by_key(|(colour, count)| (std::cmp::Reverse(*count), *colour));
    main.truncate(COLOURS);
    main.into_iter()
        .map(|(colour, count)| (colour, count as f32 * 100.0 / total.max(1) as f32))
        .filter(|(_, share)| *share >= 0.5)
        .collect()
}

/// The box around everything that is not the background, and how thick its
/// lines are in the middle of them all.
fn drawn(picture: &Picture, area: Rect, back: Colour) -> Option<(Rect, i32)> {
    let (width, height) = (area.width as usize, area.height as usize);
    let is: Vec<bool> = (0..width * height)
        .map(|i| {
            let (x, y) = ((i % width) as i32, (i / width) as i32);
            apart(colour(picture, area.x + x, area.y + y), back) > DRAWN
        })
        .collect();
    // For each drawn pixel, how long its row and its column go on.
    let mut runs = vec![i32::MAX; is.len()];
    let mut line = |at: &dyn Fn(usize) -> usize, length: usize| {
        let mut i = 0;
        while i < length {
            let start = i;
            while i < length && is[at(i)] {
                i += 1;
            }
            for j in start..i {
                let run = &mut runs[at(j)];
                *run = (*run).min((i - start) as i32);
            }
            i += 1;
        }
    };
    for y in 0..height {
        line(&|x| y * width + x, width);
    }
    for x in 0..width {
        line(&|y| y * width + x, height);
    }
    let on = || (0..is.len()).filter(|&i| is[i]);
    let (left, right) = (
        on().map(|i| i % width).min()?,
        on().map(|i| i % width).max()?,
    );
    let (top, bottom) = (on().next()? / width, on().next_back()? / width);
    let mut thick: Vec<i32> = on().map(|i| runs[i]).collect();
    let middle = thick.len() / 2;
    let thick = *thick.select_nth_unstable(middle).1;
    Some((
        Rect {
            x: area.x + left as i32,
            y: area.y + top as i32,
            width: (right - left + 1) as i32,
            height: (bottom - top + 1) as i32,
        },
        thick,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// White, 200 by 100, with boxes drawn on it.
    fn page(boxes: &[(Rect, Colour)]) -> Picture {
        let mut picture = Picture::plain(200, 100, 255);
        for (area, [r, g, b]) in boxes {
            for y in area.y..area.y + area.height {
                for x in area.x..area.x + area.width {
                    let at = ((y * 200 + x) * 4) as usize;
                    picture.pixels[at..at + 3].copy_from_slice(&[*b, *g, *r]);
                }
            }
        }
        picture
    }

    fn at(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn a_thin_and_a_thick_line_are_told_apart_with_their_colours() {
        let picture = page(&[
            (at(20, 20, 100, 2), [0xE6, 0x39, 0x46]),
            (at(20, 60, 100, 9), [0x1D, 0x35, 0x57]),
        ]);
        let said = tell(&picture, &[Spot::At((0.3, 0.21)), Spot::At((0.3, 0.64))]);
        assert!(
            said.contains("colour E63946, 100 px across, 2 px down, 2 px thick"),
            "{said}"
        );
        assert!(said.contains("colour 1D3557"), "{said}");
        assert!(said.contains("9 px thick"), "{said}");
    }

    #[test]
    fn a_slanted_line_is_as_thick_as_it_looks() {
        let mut picture = page(&[]);
        for y in 0..100_i32 {
            for x in 0..200_i32 {
                // 6 pixels from side to side of a line at 45 degrees.
                if (x - y - 40).abs() as f32 / std::f32::consts::SQRT_2 <= 3.0 {
                    let at = ((y * 200 + x) * 4) as usize;
                    picture.pixels[at..at + 3].fill(0);
                }
            }
        }
        let said = tell(&picture, &[Spot::At((0.45, 0.5))]);
        let thick: f32 = said
            .rsplit(", ")
            .next()
            .and_then(|end| end.split(' ').next())
            .unwrap()
            .parse()
            .unwrap();
        assert!((5.0..=7.0).contains(&thick), "{said}");
    }

    #[test]
    fn an_area_gives_its_colours_and_the_size_of_what_is_in_it() {
        // Two stems of a letter, 4 thick and 30 high.
        let picture = page(&[
            (at(50, 30, 4, 30), [0, 0, 0]),
            (at(70, 30, 4, 30), [0, 0, 0]),
        ]);
        let said = tell(&picture, &[Spot::Area((0.1, 0.1), (0.9, 0.9))]);
        assert!(said.contains("colours FFFFFF 98%, 000000 2%"), "{said}");
        assert!(said.contains("24 px wide and 30 px high"), "{said}");
        assert!(said.contains("about 4 px thick"), "{said}");
        // Nothing but background has no size.
        let empty = tell(&page(&[]), &[Spot::Area((0.0, 0.0), (1.0, 1.0))]);
        assert!(!empty.contains("something"), "{empty}");
    }

    #[test]
    fn spots_are_checked() {
        assert_eq!(Spot::read("0.5 0.3"), Ok(Spot::At((0.5, 0.3))));
        assert!(Spot::read("0.1 0.2 0.4 0.5").is_ok());
        for wrong in ["", "0.5", "1.5 0.3", "a b", "0.4 0.4 0.1 0.5", "NaN 0.5"] {
            assert!(Spot::read(wrong).is_err(), "{wrong}");
        }
    }
}
