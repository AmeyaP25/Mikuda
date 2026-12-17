//! Where everything goes. Plain numbers, so it can be tested.

use crate::screen::Rect;

/// Room for the character, in points.
pub const ROOM: (f32, f32) = (124.0, 120.0);
/// The middle of the cloud in that room.
pub const CENTRE: (f32, f32) = (62.0, 58.0);
pub const CLOUD: f32 = 108.0;
/// The bar starts this far below the top, tucked under the cloud. Low enough
/// that the cloud does not cover the top of a button.
pub const BAR_TOP: f32 = 106.0;
const WIDEST: f32 = 370.0;
const TALLEST: f32 = 108.0;
/// The first place, from the right and bottom of the free screen area.
const FIRST: (f32, f32) = (210.0, 260.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Stopped,
    /// Listening, thinking, working, done.
    Busy,
    Paused,
    Typing,
    /// An error or another message.
    Message,
    Asking,
    /// What the brain says.
    Reply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Stop,
    Resume,
    Cancel,
    Confirm,
    Close,
}

fn px(points: f32, scale: f32) -> i32 {
    (points * scale).round() as i32
}

pub fn room(at: (i32, i32), scale: f32) -> Rect {
    Rect {
        x: at.0,
        y: at.1,
        width: px(ROOM.0, scale),
        height: px(ROOM.1, scale),
    }
}

/// The first place on a monitor whose free area is `free`.
pub fn first_place(free: Rect, scale: f32) -> (i32, i32) {
    let at = (
        free.x + free.width - px(FIRST.0, scale),
        free.y + free.height - px(FIRST.1, scale),
    );
    keep_inside(at, free, scale)
}

/// Keep the character, and the tallest bar under it, on the screen.
pub fn keep_inside(at: (i32, i32), free: Rect, scale: f32) -> (i32, i32) {
    let width = px(ROOM.0, scale);
    let height = px(BAR_TOP + TALLEST, scale);
    (
        at.0.min(free.x + free.width - width).max(free.x),
        at.1.min(free.y + free.height - height).max(free.y),
    )
}

/// The bar and its buttons, in real pixels on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub area: Rect,
    pub buttons: Vec<(Button, Rect)>,
}

/// In the middle under the character. Every bar with Stop has the same width,
/// so Stop never moves under the user's hand. Near an edge the bar slides
/// inside the screen, the same way in every state.
pub fn bar(kind: Kind, at: (i32, i32), free: Rect, scale: f32) -> Bar {
    let (width, height) = match kind {
        Kind::Stopped => (150.0, 44.0),
        Kind::Busy | Kind::Paused | Kind::Typing => (WIDEST, 44.0),
        Kind::Message => (WIDEST, 60.0),
        Kind::Asking | Kind::Reply => (WIDEST, TALLEST),
    };
    let (width, height) = (px(width, scale), px(height, scale));
    let middle = at.0 + px(CENTRE.0, scale);
    let left = (middle - width / 2)
        .min(free.x + free.width - width)
        .max(free.x);
    let area = Rect {
        x: left,
        y: at.1 + px(BAR_TOP, scale),
        width,
        height,
    };
    Bar {
        buttons: buttons(kind, area, scale),
        area,
    }
}

fn buttons(kind: Kind, area: Rect, scale: f32) -> Vec<(Button, Rect)> {
    let p = |points: f32| px(points, scale);
    let place = |from_right: f32, top: f32, width: f32| Rect {
        x: area.x + area.width - p(from_right) - p(width),
        y: area.y + p(top),
        width: p(width),
        height: p(32.0),
    };
    let stop = place(6.0, 6.0, 32.0);
    // Where other buttons end, counted from the right.
    let free = 46.0;
    let mut buttons = Vec::new();
    if kind != Kind::Stopped {
        buttons.push((Button::Stop, stop));
    }
    match kind {
        Kind::Paused | Kind::Message => {
            buttons.push((Button::Resume, place(free, 6.0, 78.0)));
        }
        Kind::Asking => {
            buttons.push((Button::Confirm, place(10.0, 68.0, 92.0)));
            buttons.push((Button::Cancel, place(110.0, 68.0, 78.0)));
        }
        _ => {}
    }
    buttons
}

/// The X, at the top left of the character's room.
pub fn close(at: (i32, i32), scale: f32) -> Rect {
    Rect {
        x: at.0,
        y: at.1,
        width: px(28.0, scale),
        height: px(28.0, scale),
    }
}

/// Whether a place is on the cloud itself.
pub fn on_cloud(at: (i32, i32), scale: f32, x: i32, y: i32) -> bool {
    let dx = x as f32 - (at.0 as f32 + CENTRE.0 * scale);
    let dy = y as f32 - (at.1 as f32 + CENTRE.1 * scale);
    dx.hypot(dy) <= CLOUD / 2.0 * scale
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [Kind; 7] = [
        Kind::Stopped,
        Kind::Busy,
        Kind::Paused,
        Kind::Typing,
        Kind::Message,
        Kind::Asking,
        Kind::Reply,
    ];

    fn inside(inner: Rect, outer: Rect) -> bool {
        inner.x >= outer.x
            && inner.y >= outer.y
            && inner.x + inner.width <= outer.x + outer.width
            && inner.y + inner.height <= outer.y + outer.height
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    }

    #[test]
    fn buttons_never_overlap_or_leave_the_screen() {
        let free = Rect {
            x: -1920,
            y: 0,
            width: 1920,
            height: 1040,
        };
        for scale in [1.0, 1.5, 2.0] {
            let corners = [
                first_place(free, scale),
                keep_inside((-9999, -9999), free, scale),
                keep_inside((9999, 9999), free, scale),
            ];
            for at in corners {
                assert!(inside(room(at, scale), free), "{at:?} {scale}");
                for kind in KINDS {
                    let bar = bar(kind, at, free, scale);
                    assert!(inside(bar.area, free), "{kind:?} {at:?} {scale}");
                    for (i, (_, a)) in bar.buttons.iter().enumerate() {
                        assert!(inside(*a, bar.area), "{kind:?} {at:?} {scale}");
                        for (_, b) in &bar.buttons[i + 1..] {
                            assert!(!overlap(*a, *b), "{kind:?} {at:?} {scale}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_bar_sits_in_the_middle_under_the_character() {
        let free = Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        for scale in [1.0, 1.5, 2.0] {
            let at = (800, 300);
            let middle = at.0 + px(CENTRE.0, scale);
            for kind in KINDS {
                let area = bar(kind, at, free, scale).area;
                let centre = area.x + area.width / 2;
                assert!((centre - middle).abs() <= 1, "{kind:?} {scale}");
            }
        }
    }

    #[test]
    fn stop_stays_put_in_every_state() {
        let free = Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        for at in [first_place(free, 1.5), (0, 0)] {
            let stops: Vec<Rect> = KINDS
                .into_iter()
                .filter_map(|kind| {
                    bar(kind, at, free, 1.5)
                        .buttons
                        .into_iter()
                        .find(|b| b.0 == Button::Stop)
                        .map(|b| b.1)
                })
                .collect();
            assert!(stops.windows(2).all(|w| w[0] == w[1]), "{stops:?}");
        }
    }
}
