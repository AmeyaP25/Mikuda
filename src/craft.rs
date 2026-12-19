//! A design made by hand in Figma: reads its parts, and works out where they
//! go on the screen. The pointer and the keys are in `hands/design.rs`.

use crate::{
    guard::Shot,
    live,
    screen::{Picture, Rect},
    system::Thing,
};

/// Most parts in one act.
pub const PARTS_AT_MOST: usize = 40;
const LARGEST: f32 = 20_000.0;
/// The middle of a line of Inter, from the top of its layer, for size 1.
const MIDDLE: f32 = 0.605;
/// How far a colour on the screen may be off and still be the page.
const SAME: u8 = 4;

/// Left, top, width and height, in the page's own pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// A new page. Its place is on Figma's canvas.
    Page(Place, String),
    /// A square and a name for each colour, above the page.
    Colours(Vec<String>),
    /// Drawn by dragging.
    Box {
        at: Place,
        oval: bool,
        colour: String,
        round: f32,
    },
    /// Typed. `y` is the middle of the line.
    Text {
        x: f32,
        y: f32,
        size: f32,
        colour: String,
        bold: bool,
        words: String,
    },
    /// What hands cannot do quickly, as SVG code.
    Svg(Place, String),
}

/// The next word of a line, which then begins after it.
fn next<'a>(rest: &mut &'a str) -> &'a str {
    let (word, after) = rest.split_once(char::is_whitespace).unwrap_or((*rest, ""));
    *rest = after.trim_start();
    word
}

fn number(rest: &mut &str, what: &str) -> Result<f32, String> {
    next(rest)
        .parse::<f32>()
        .ok()
        .filter(|n| n.abs() <= LARGEST)
        .ok_or_else(|| format!("It needs a number for its {what}."))
}

fn place(rest: &mut &str) -> Result<Place, String> {
    let at = Place {
        x: number(rest, "left")?,
        y: number(rest, "top")?,
        width: number(rest, "width")?,
        height: number(rest, "height")?,
    };
    if at.width < 0.1 || at.height < 0.1 {
        return Err("The width and height must be more than 0.".into());
    }
    Ok(at)
}

fn colour(word: &str) -> Result<String, String> {
    let hex = word.trim_start_matches('#');
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(hex.to_uppercase())
    } else {
        Err(format!("\"{word}\" is not a colour such as #1B1F2E."))
    }
}

/// The number in `name="..."` of the first tag.
fn size_in(code: &str, name: &str) -> Option<f32> {
    let tag = &code[..code.find('>')?];
    let rest = tag.split_once(&format!(" {name}=\""))?.1;
    rest[..rest.find('"')?]
        .trim_end_matches("px")
        .parse()
        .ok()
        .filter(|n| (0.1..=LARGEST).contains(n))
}

impl Part {
    /// One line, such as "box 24 96 220 640 #FFFFFF 16".
    pub fn read(line: &str) -> Result<Self, String> {
        let mut rest = line.trim();
        let rest = &mut rest;
        let verb = next(rest).to_lowercase();
        match verb.as_str() {
            "page" => Ok(Self::Page(place(rest)?, colour(next(rest))?)),
            "colours" | "colors" => {
                let all = rest
                    .split_whitespace()
                    .map(colour)
                    .collect::<Result<Vec<_>, _>>()?;
                if all.is_empty() || all.len() > 24 {
                    return Err("Give 1 to 24 colours.".into());
                }
                Ok(Self::Colours(all))
            }
            "box" | "oval" => {
                let at = place(rest)?;
                let colour = colour(next(rest))?;
                let round = match next(rest) {
                    "" => 0.0,
                    word => word
                        .parse::<f32>()
                        .ok()
                        .filter(|n| (0.0..=LARGEST).contains(n))
                        .ok_or("After the colour comes only how round the corners are.")?,
                };
                Ok(Self::Box {
                    at,
                    oval: verb == "oval",
                    colour,
                    round,
                })
            }
            "text" => {
                let x = number(rest, "left")?;
                let y = number(rest, "middle")?;
                let size = number(rest, "size")?;
                if !(1.0..=1000.0).contains(&size) {
                    return Err("The text size must be 1 to 1000.".into());
                }
                let colour = colour(next(rest))?;
                let bold = rest.strip_prefix("bold ").map(str::trim_start);
                let words = bold.unwrap_or(rest);
                if words.is_empty() {
                    return Err("Its words come last.".into());
                }
                Ok(Self::Text {
                    x,
                    y,
                    size,
                    colour,
                    bold: bold.is_some(),
                    words: words.into(),
                })
            }
            "svg" => {
                let x = number(rest, "left")?;
                let y = number(rest, "top")?;
                if !live::is_svg(rest) {
                    return Err("After the left and top comes the code, from <svg on.".into());
                }
                let size = |name| {
                    size_in(rest, name)
                        .ok_or_else(|| format!("The svg tag needs a {name} in page pixels."))
                };
                let at = Place {
                    x,
                    y,
                    width: size("width")?,
                    height: size("height")?,
                };
                Ok(Self::Svg(at, (*rest).into()))
            }
            _ => Err(format!(
                "A part begins with page, colours, box, oval, text or svg, not \"{verb}\"."
            )),
        }
    }

    /// What it is, for the bar.
    pub fn words(&self) -> String {
        match self {
            Self::Page(..) => "Making the page".into(),
            Self::Colours(_) => "Making the colour sheet".into(),
            Self::Box { oval: true, .. } => "Drawing a circle".into(),
            Self::Box { .. } => "Drawing a box".into(),
            Self::Text { words, .. } => format!("Typing {}", live::quote(words)),
            Self::Svg(_, code) => format!(
                "Adding {}",
                live::last_part(code).unwrap_or_else(|| "details".into())
            ),
        }
    }
}

/// The page as SVG code: Figma makes a frame of it.
pub fn page_code(at: Place, colour: &str) -> String {
    let (width, height) = (written(at.width), written(at.height));
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" \
         viewBox=\"0 0 {width} {height}\"><rect id=\"Page\" width=\"{width}\" \
         height=\"{height}\" fill=\"#{colour}\"/></svg>"
    )
}

/// The colour sheet and its place, above the page.
pub fn colour_sheet(colours: &[String]) -> (Place, String) {
    const EACH: usize = 112;
    const HEIGHT: usize = 124;
    let width = (colours.len() * EACH).max(EACH) - 16;
    let squares: String = colours
        .iter()
        .enumerate()
        .map(|(i, colour)| {
            let x = i * EACH;
            format!(
                "<rect x=\"{x}\" width=\"96\" height=\"96\" rx=\"12\" fill=\"#{colour}\"/>\
                 <text x=\"{x}\" y=\"118\" font-family=\"Inter\" font-size=\"14\" \
                 fill=\"#8A8F98\">#{colour}</text>"
            )
        })
        .collect();
    let at = Place {
        x: 0.0,
        y: -(HEIGHT as f32) - 60.0,
        width: width as f32,
        height: HEIGHT as f32,
    };
    let code = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{HEIGHT}\" \
         viewBox=\"0 0 {width} {HEIGHT}\"><g id=\"Colours\">{squares}</g></svg>"
    );
    (at, code)
}

/// A number as typed into a field: at most 2 decimals, none if it is whole.
pub fn written(number: f32) -> String {
    let text = format!("{number:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.into()
}

/// The top of a text layer whose line has its middle at `y`.
pub fn text_top(y: f32, size: f32) -> f32 {
    y - size * MIDDLE
}

/// Where the page is on the screen.
#[derive(Clone, Debug)]
pub struct Page {
    /// Its place on the canvas.
    pub at: Place,
    /// Its top left on the screen.
    pub left: i32,
    pub top: i32,
    /// Screen pixels for one of its own.
    pub scale: f32,
    /// The picture it was found in.
    pub shot: Shot,
    /// Whether drawn shapes count from the page's corner, or from the
    /// canvas's. `None` until it was seen to be right.
    pub drawn_inside: Option<bool>,
    /// The same for what is pasted.
    pub pasted_inside: Option<bool>,
}

impl Page {
    /// Find it in a picture where the view was fitted to it: the flat area of
    /// its colour around the middle of the window.
    pub fn find(at: Place, colour: &str, shot: &Shot, picture: &Picture) -> Option<Self> {
        let hex = u32::from_str_radix(colour, 16).ok()?;
        let wanted = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8];
        let area = shot.monitor.area;
        let (x, y) = shot.front.as_ref()?.area.middle();
        let (x, y) = (x - area.x, y - area.y);
        let is = |x: i32, y: i32| {
            pixel(picture, x, y)
                .is_some_and(|p| p.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= SAME))
        };
        if !is(x, y) {
            return None;
        }
        let go = |dx: i32, dy: i32| {
            (1..)
                .take_while(|n| is(x + dx * n, y + dy * n))
                .last()
                .unwrap_or(0)
        };
        let (left, right) = (x - go(-1, 0), x + go(1, 0));
        let (top, bottom) = (y - go(0, -1), y + go(0, 1));
        let scale = (right - left + 1) as f32 / at.width;
        // Figma's toolbar may hide its lower end, so that may be short.
        let high = (bottom - top + 1) as f32 / (at.height * scale);
        if !(0.6..=1.05).contains(&high) || right - left < 40 {
            return None;
        }
        Some(Self {
            at,
            left: left + area.x,
            top: top + area.y,
            scale,
            shot: shot.clone(),
            drawn_inside: None,
            pasted_inside: None,
        })
    }

    /// A place of the page, on the screen.
    pub fn point(&self, x: f32, y: f32) -> (i32, i32) {
        (
            self.left + (x * self.scale).round() as i32,
            self.top + (y * self.scale).round() as i32,
        )
    }

    /// A part of the page, on the screen.
    pub fn area(&self, at: Place) -> Rect {
        let (x, y) = self.point(at.x, at.y);
        let (right, bottom) = self.point(at.x + at.width, at.y + at.height);
        Rect {
            x,
            y,
            width: (right - x).max(1),
            height: (bottom - y).max(1),
        }
    }

    /// What to type as X and Y.
    pub fn numbers(&self, at: Place, inside: bool) -> (f32, f32) {
        if inside {
            (at.x, at.y)
        } else {
            (at.x + self.at.x, at.y + self.at.y)
        }
    }

    /// Whether the window is still where it was when the page was found.
    pub fn still(&self, shot: &Shot) -> bool {
        self.shot.monitor == shot.monitor
            && matches!((&self.shot.front, &shot.front), (Some(a), Some(b))
                if a.id == b.id && a.area == b.area)
    }
}

/// Red, green and blue.
fn pixel(picture: &Picture, x: i32, y: i32) -> Option<[u8; 3]> {
    if x < 0 || y < 0 || x >= picture.width || y >= picture.height {
        return None;
    }
    let at = (y as usize * picture.width as usize + x as usize) * 4;
    let p = picture.pixels.get(at..at + 3)?;
    Some([p[2], p[1], p[0]])
}

/// Whether something new shows in an area of the picture. `None` when the area
/// is outside it, so nobody can tell.
pub fn changed(before: &Picture, after: &Picture, area: Rect) -> Option<bool> {
    let (mut all, mut new) = (0_u32, 0_u32);
    for y in area.y.max(0)..(area.y + area.height).min(before.height) {
        for x in area.x.max(0)..(area.x + area.width).min(before.width) {
            let (Some(a), Some(b)) = (pixel(before, x, y), pixel(after, x, y)) else {
                continue;
            };
            all += 1;
            new += u32::from(a.iter().zip(b).any(|(a, b)| a.abs_diff(b) > 6));
        }
    }
    (all > 0).then(|| new * 200 > all)
}

/// The places to type into, in the panel on Figma's right.
#[derive(Clone, Debug, PartialEq)]
pub struct Fields {
    pub x: (i32, i32),
    pub width: (i32, i32),
    pub colour: Option<(i32, i32)>,
    pub round: Option<(i32, i32)>,
    /// Its name changes with the size, so it is kept.
    pub size: Option<((i32, i32), String)>,
}

impl Fields {
    /// `None` while the panel does not show a selected layer.
    pub fn find(things: &[Thing]) -> Option<Self> {
        let topmost = |is: &dyn Fn(&Thing) -> bool| {
            things
                .iter()
                .filter(|thing| is(thing))
                .min_by_key(|thing| thing.area.y)
        };
        let named = |name: &str| {
            topmost(&|t| matches!(t.kind, "field" | "choice") && t.name.trim() == name)
                .map(|thing| thing.area.middle())
        };
        let width = named("Width")?;
        // Windows does not list the X field, but names it under the pointer.
        // It is as far below the word Position as the turn button is below
        // the word Rotation, and above Width.
        let rotation = topmost(&|t| t.kind == "text" && t.name.trim() == "Rotation")?
            .area
            .middle();
        let turn = topmost(&|t| t.kind == "button" && t.name.starts_with("Rotate"))?
            .area
            .middle();
        let position = things
            .iter()
            .filter(|t| t.kind == "text" && t.name.trim() == "Position")
            .map(|t| t.area.middle())
            .filter(|(_, y)| *y < rotation.1)
            .max_by_key(|(_, y)| *y)?;
        let size = topmost(&|t| t.kind == "choice" && t.name.starts_with("Font size"))
            .map(|t| (t.area.middle(), t.name.clone()));
        Some(Self {
            x: named("X-position").unwrap_or((width.0, position.1 + turn.1 - rotation.1)),
            width,
            colour: named("Color"),
            round: named("Corner radius"),
            size,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_read_and_wrong_ones_are_refused() {
        assert_eq!(
            Part::read("box 24 96 220.5 640 #ffffff 16").unwrap(),
            Part::Box {
                at: Place {
                    x: 24.0,
                    y: 96.0,
                    width: 220.5,
                    height: 640.0
                },
                oval: false,
                colour: "FFFFFF".into(),
                round: 16.0,
            }
        );
        assert_eq!(
            Part::read("text 40 60 22 #222222 bold Nexa AI").unwrap(),
            Part::Text {
                x: 40.0,
                y: 60.0,
                size: 22.0,
                colour: "222222".into(),
                bold: true,
                words: "Nexa AI".into(),
            }
        );
        let svg = "svg 10 -20 <svg xmlns=\"x\" stroke-width=\"3\" width=\"32\" height=\"24px\">";
        match Part::read(svg).unwrap() {
            Part::Svg(at, code) => {
                assert_eq!((at.x, at.y, at.width, at.height), (10.0, -20.0, 32.0, 24.0));
                assert!(code.starts_with("<svg"));
            }
            other => panic!("{other:?}"),
        }
        for bad in [
            "",
            "box 1 2 3 #FFFFFF",
            "box 1 2 0 4 #FFFFFF",
            "box 1 2 3 4 white",
            "box 1 2 3 4 #FFFFFF round",
            "box 1 2 NaN 4 #FFFFFF",
            "text 1 2 12 #FFFFFF",
            "svg 1 2 hello",
            "svg 1 2 <svg viewBox=\"0 0 1 1\">",
            "colours",
            "star 1 2 3 4 #FFFFFF",
        ] {
            assert!(Part::read(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn numbers_are_typed_short() {
        assert_eq!(written(24.0), "24");
        assert_eq!(written(220.5), "220.5");
        assert_eq!(written(-0.001), "0");
        assert_eq!(written(1440.0), "1440");
    }

    fn thing(kind: &'static str, name: &str, x: i32, y: i32) -> Thing {
        Thing {
            kind,
            name: name.into(),
            address: None,
            keys: None,
            area: Rect {
                x: x - 10,
                y: y - 8,
                width: 20,
                height: 16,
            },
        }
    }

    #[test]
    fn the_x_field_is_found_from_the_words_around_it() {
        let mut things = vec![
            thing("text", "Position", 961, 131),
            thing("text", "Position", 940, 183),
            thing("text", "Rotation", 940, 217),
            thing("button", "Rotate 90\u{2da} right", 967, 233),
            thing("field", "Width", 951, 303),
            thing("choice", "Color", 953, 617),
            thing("choice", "Color", 953, 434),
            thing("choice", "Font size: 14 px", 975, 490),
        ];
        let fields = Fields::find(&things).unwrap();
        assert_eq!(fields.x, (951, 199));
        assert_eq!(fields.colour, Some((953, 434)));
        assert_eq!(fields.round, None);
        assert_eq!(fields.size.unwrap().1, "Font size: 14 px");
        things.retain(|t| t.name != "Width");
        assert_eq!(Fields::find(&things), None);
    }
}
