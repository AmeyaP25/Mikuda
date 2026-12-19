//! Screens that count in points (Mac) laid out in real pixels.
//!
//! A Retina screen has 2 pixels a point, a normal one 1. Multiplying every
//! place by one scaling would make screens overlap, so each screen is laid
//! edge to edge beside one already placed, in pixels.
//!
//! Plain numbers only, so the tests run on every system.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use crate::screen::Rect;

/// A screen as the system gives it: its place in points and its pixels a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Points {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
}

impl Points {
    fn right(&self) -> f64 {
        self.x + self.width
    }

    fn bottom(&self) -> f64 {
        self.y + self.height
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }

    fn size(&self) -> (i32, i32) {
        (
            (self.width * self.scale).round() as i32,
            (self.height * self.scale).round() as i32,
        )
    }
}

/// Screens that touch closer than this count as touching.
const TOUCH: f64 = 0.5;

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < TOUCH
}

/// The pixel place of each screen, in the same order. The main screen is the
/// one at 0,0 in points, and stays at 0,0 in pixels.
pub fn lay_out(screens: &[Points]) -> Vec<Rect> {
    let mut placed: Vec<Option<Rect>> = vec![None; screens.len()];
    let main = screens
        .iter()
        .position(|s| near(s.x, 0.0) && near(s.y, 0.0))
        .unwrap_or(0);
    if let Some(first) = screens.get(main) {
        let (width, height) = first.size();
        placed[main] = Some(Rect {
            x: 0,
            y: 0,
            width,
            height,
        });
    }
    // Each round places every screen that touches one already placed.
    loop {
        let mut more = false;
        for (i, screen) in screens.iter().enumerate() {
            if placed[i].is_some() {
                continue;
            }
            let found = screens.iter().zip(&placed).find_map(|(other, at)| {
                let at = (*at)?;
                beside(screen, other, at)
            });
            if let Some(rect) = found {
                placed[i] = Some(rect);
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    // A screen that touches none: its points times its own scaling.
    screens
        .iter()
        .zip(placed)
        .map(|(screen, at)| {
            at.unwrap_or_else(|| {
                let (width, height) = screen.size();
                Rect {
                    x: (screen.x * screen.scale).round() as i32,
                    y: (screen.y * screen.scale).round() as i32,
                    width,
                    height,
                }
            })
        })
        .collect()
}

/// Where `screen` goes if it touches `other`, which is placed `at`. The shift
/// along the shared edge is counted in the placed screen's pixels.
fn beside(screen: &Points, other: &Points, at: Rect) -> Option<Rect> {
    let (width, height) = screen.size();
    let along_x = at.x + ((screen.x - other.x) * other.scale).round() as i32;
    let along_y = at.y + ((screen.y - other.y) * other.scale).round() as i32;
    let (x, y) = if near(screen.x, other.right()) {
        (at.x + at.width, along_y)
    } else if near(screen.right(), other.x) {
        (at.x - width, along_y)
    } else if near(screen.y, other.bottom()) {
        (along_x, at.y + at.height)
    } else if near(screen.bottom(), other.y) {
        (along_x, at.y - height)
    } else {
        return None;
    };
    Some(Rect {
        x,
        y,
        width,
        height,
    })
}

/// A pixel place in points, for the system. Off every screen: as on the
/// nearest one.
pub fn to_points(screens: &[Points], pixels: &[Rect], x: i32, y: i32) -> (f64, f64) {
    let index = pixels
        .iter()
        .position(|rect| rect.contains(x, y))
        .or_else(|| nearest(pixels, x, y));
    match index {
        Some(i) => {
            let (screen, rect) = (screens[i], pixels[i]);
            (
                screen.x + f64::from(x - rect.x) / screen.scale,
                screen.y + f64::from(y - rect.y) / screen.scale,
            )
        }
        None => (f64::from(x), f64::from(y)),
    }
}

/// A place in points, from the system, in pixels.
pub fn to_pixels(screens: &[Points], pixels: &[Rect], x: f64, y: f64) -> (i32, i32) {
    let index = screens.iter().position(|screen| screen.contains(x, y));
    let index = index.or_else(|| {
        let centres: Vec<Rect> = screens
            .iter()
            .map(|s| Rect {
                x: s.x as i32,
                y: s.y as i32,
                width: s.width as i32,
                height: s.height as i32,
            })
            .collect();
        nearest(&centres, x as i32, y as i32)
    });
    match index {
        Some(i) => {
            let (screen, rect) = (screens[i], pixels[i]);
            (
                rect.x + ((x - screen.x) * screen.scale).round() as i32,
                rect.y + ((y - screen.y) * screen.scale).round() as i32,
            )
        }
        None => (x.round() as i32, y.round() as i32),
    }
}

/// What is left of a screen in pixels when bars cover its edges. `gaps` are in
/// points: left, top, right, bottom. Never less than a tenth of the screen,
/// in case the system says something odd.
pub fn inset(area: Rect, gaps: [f64; 4], scale: f64) -> Rect {
    let [left, top, right, bottom] = gaps.map(|gap| (gap.max(0.0) * scale).round() as i32);
    let width = area.width - left - right;
    let height = area.height - top - bottom;
    if width < area.width / 10 || height < area.height / 10 {
        return area;
    }
    Rect {
        x: area.x + left,
        y: area.y + top,
        width,
        height,
    }
}

fn nearest(rects: &[Rect], x: i32, y: i32) -> Option<usize> {
    let distance = |rect: &Rect| {
        let dx = (rect.x - x).max(x - (rect.x + rect.width - 1)).max(0);
        let dy = (rect.y - y).max(y - (rect.y + rect.height - 1)).max(0);
        i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy)
    };
    (0..rects.len()).min_by_key(|i| distance(&rects[*i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(x: f64, y: f64, width: f64, height: f64, scale: f64) -> Points {
        Points {
            x,
            y,
            width,
            height,
            scale,
        }
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    }

    #[test]
    fn a_retina_screen_alone_is_twice_its_points() {
        let screens = [points(0.0, 0.0, 1440.0, 900.0, 2.0)];
        let rects = lay_out(&screens);
        assert_eq!(
            rects[0],
            Rect {
                x: 0,
                y: 0,
                width: 2880,
                height: 1800
            }
        );
        assert_eq!(to_pixels(&screens, &rects, 720.0, 450.0), (1440, 900));
        assert_eq!(to_points(&screens, &rects, 1440, 900), (720.0, 450.0));
    }

    #[test]
    fn mixed_screens_lie_edge_to_edge_in_every_direction() {
        // Retina main, a normal one on the right and higher, one on the left,
        // one above and one below.
        let screens = [
            points(0.0, 0.0, 1440.0, 900.0, 2.0),
            points(1440.0, -180.0, 1920.0, 1080.0, 1.0),
            points(-1920.0, 0.0, 1920.0, 1080.0, 1.0),
            points(0.0, -1080.0, 1920.0, 1080.0, 1.0),
            points(200.0, 900.0, 1280.0, 800.0, 2.0),
        ];
        let rects = lay_out(&screens);
        assert_eq!(
            rects[0],
            Rect {
                x: 0,
                y: 0,
                width: 2880,
                height: 1800
            }
        );
        assert_eq!(
            rects[1],
            Rect {
                x: 2880,
                y: -360,
                width: 1920,
                height: 1080
            }
        );
        assert_eq!(
            rects[2],
            Rect {
                x: -1920,
                y: 0,
                width: 1920,
                height: 1080
            }
        );
        assert_eq!(
            rects[3],
            Rect {
                x: 0,
                y: -1080,
                width: 1920,
                height: 1080
            }
        );
        assert_eq!(
            rects[4],
            Rect {
                x: 400,
                y: 1800,
                width: 2560,
                height: 1600
            }
        );
        for i in 0..rects.len() {
            for j in i + 1..rects.len() {
                assert!(!overlap(rects[i], rects[j]), "{i} and {j} overlap");
            }
        }
    }

    #[test]
    fn places_go_there_and_back_on_every_screen() {
        let screens = [
            points(0.0, 0.0, 1440.0, 900.0, 2.0),
            points(1440.0, -180.0, 1920.0, 1080.0, 1.0),
            points(-1920.0, 0.0, 1920.0, 1080.0, 1.0),
        ];
        let rects = lay_out(&screens);
        for (x, y) in [
            (10.5, 20.0),
            (1500.0, -100.0),
            (-5.0, 500.0),
            (1439.5, 899.5),
        ] {
            let (px, py) = to_pixels(&screens, &rects, x, y);
            let (bx, by) = to_points(&screens, &rects, px, py);
            assert!((bx - x).abs() <= 0.5 && (by - y).abs() <= 0.5, "{x},{y}");
        }
        // The right screen's top left in pixels.
        assert_eq!(to_pixels(&screens, &rects, 1440.0, -180.0), (2880, -360));
        // Off every screen: as on the nearest.
        assert_eq!(
            to_points(&screens, &rects, 2880 + 1920 + 50, -360),
            (3410.0, -180.0)
        );
    }

    #[test]
    fn a_screen_that_touches_none_still_gets_a_place() {
        let screens = [
            points(0.0, 0.0, 1440.0, 900.0, 2.0),
            points(5000.0, 0.0, 1000.0, 800.0, 1.0),
        ];
        let rects = lay_out(&screens);
        assert_eq!(
            rects[1],
            Rect {
                x: 5000,
                y: 0,
                width: 1000,
                height: 800
            }
        );
    }

    #[test]
    fn the_menu_bar_and_dock_are_left_out() {
        let area = Rect {
            x: 100,
            y: 0,
            width: 2880,
            height: 1800,
        };
        // A menu bar of 25 points on top and a Dock of 70 at the bottom.
        assert_eq!(
            inset(area, [0.0, 25.0, 0.0, 70.0], 2.0),
            Rect {
                x: 100,
                y: 50,
                width: 2880,
                height: 1610
            }
        );
        // A Dock on the left.
        assert_eq!(inset(area, [60.0, 0.0, 0.0, 0.0], 1.0).x, 160);
        // Nonsense keeps the whole screen.
        assert_eq!(inset(area, [0.0, 2000.0, 0.0, 0.0], 1.0), area);
    }
}
