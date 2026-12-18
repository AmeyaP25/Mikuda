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
/// The bar is always one row.
const TALL: f32 = 44.0;
/// As wide as its words, but never wider than this.
const WIDEST: f32 = 370.0;
/// The same for what the user must be able to read in full: a question on the
/// bar, and a message.
const WIDEST_ASKING: f32 = 640.0;
const WIDEST_MESSAGE: f32 = 560.0;
/// Before the words, and after them when nothing else comes.
pub const EDGE: f32 = 18.0;
/// Between the words and the first button.
const GAP: f32 = 10.0;
/// Room for the jumping dots or the ring, with the space to the words.
pub const DOTS: f32 = 28.0;
pub const RING: f32 = 26.0;
/// The first place, from the right and bottom of the free screen area.
const FIRST: (f32, f32) = (210.0, 260.0);

/// The small box beside a target or our cursor.
pub const PILL: f32 = 34.0;
/// Room round it for its shadow.
pub const PILL_EDGE: f32 = 8.0;
pub const PILL_SIDE: f32 = 14.0;
const WIDEST_PILL: f32 = 420.0;
/// Between the box and what it is about.
const PILL_GAP: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Stopped,
    /// Listening, thinking, working, done.
    Busy,
    Paused,
    Typing,
    /// An error or another message.
    Message,
    /// A question that has no place on the screen to show beside.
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

/// Keep the character, and the bar under it, on the screen.
pub fn keep_inside(at: (i32, i32), free: Rect, scale: f32) -> (i32, i32) {
    let width = px(ROOM.0, scale);
    let height = px(BAR_TOP + TALL, scale);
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

/// One row, in the middle under the character, as wide as its words. `text`
/// is how wide they are, in real pixels. Near an edge it slides inside the
/// screen. `held` is where its right end must stay: while the mouse is over
/// the bar, its buttons never move away from under the user's hand.
pub fn bar(
    kind: Kind,
    text: f32,
    resume: bool,
    at: (i32, i32),
    free: Rect,
    scale: f32,
    held: Option<i32>,
) -> Bar {
    let widest = match kind {
        Kind::Asking => WIDEST_ASKING,
        Kind::Message => WIDEST_MESSAGE,
        _ => WIDEST,
    };
    // What the buttons need, from the right.
    let after = match kind {
        Kind::Stopped => EDGE,
        Kind::Asking => 224.0 + GAP,
        Kind::Paused | Kind::Message if resume => 124.0 + GAP,
        _ => 38.0 + GAP,
    };
    let widest = px(widest, scale).min(free.width);
    let width = if kind == Kind::Typing {
        widest
    } else {
        (text.ceil() as i32 + 2 + px(EDGE + after, scale)).min(widest)
    };
    let middle = at.0 + px(CENTRE.0, scale);
    let left = match held {
        Some(right) if kind != Kind::Stopped => right - width,
        _ => middle - width / 2,
    };
    let left = left.min(free.x + free.width - width).max(free.x);
    let area = Rect {
        x: left,
        y: at.1 + px(BAR_TOP, scale),
        width,
        height: px(TALL, scale),
    };
    Bar {
        buttons: buttons(kind, resume, area, scale),
        area,
    }
}

fn buttons(kind: Kind, resume: bool, area: Rect, scale: f32) -> Vec<(Button, Rect)> {
    let p = |points: f32| px(points, scale);
    let place = |from_right: f32, width: f32| Rect {
        x: area.x + area.width - p(from_right) - p(width),
        y: area.y + p(6.0),
        width: p(width),
        height: p(32.0),
    };
    let mut buttons = Vec::new();
    if kind != Kind::Stopped {
        buttons.push((Button::Stop, place(6.0, 32.0)));
    }
    match kind {
        Kind::Paused | Kind::Message if resume => {
            buttons.push((Button::Resume, place(46.0, 78.0)));
        }
        Kind::Asking => {
            buttons.push((Button::Confirm, place(46.0, 92.0)));
            buttons.push((Button::Cancel, place(146.0, 78.0)));
        }
        _ => {}
    }
    buttons
}

fn touching(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// How wide the small box is, for words this wide, in real pixels.
pub fn pill_width(text: f32, ring: bool, scale: f32) -> i32 {
    let ring = if ring { RING } else { 0.0 };
    (text.ceil() as i32 + 2 + px(2.0 * PILL_SIDE + ring, scale)).min(px(WIDEST_PILL, scale))
}

/// Where the small box goes: close to `target`, inside `free`, and never on
/// the target or on anything in `avoid`. `None` when there is no such place.
/// A question goes above its target first; a message goes beside our cursor.
pub fn pill(
    target: Rect,
    width: i32,
    avoid: &[Rect],
    free: Rect,
    scale: f32,
    above_first: bool,
) -> Option<Rect> {
    let (height, gap) = (px(PILL, scale), px(PILL_GAP, scale));
    let right = target.x + target.width;
    let above = target.y - gap - height;
    let below = target.y + target.height + gap;
    let level = target.y + (target.height - height) / 2;
    // Its left end a little before the right end of the target, as the hand
    // comes from there. Slid inside at the edge of the screen.
    let slid = |x: i32| x.min(free.x + free.width - width).max(free.x);
    let over = slid(right - px(24.0, scale).min(target.width));
    let under = slid(right - width);
    let mut places = [
        (over, above),
        (slid(target.x), above),
        (right + gap, level),
        (target.x - gap - width, level),
        (over, below),
        (under, below),
    ];
    if !above_first {
        places.rotate_left(2);
    }
    places
        .into_iter()
        .map(|(x, y)| Rect {
            x,
            y,
            width,
            height,
        })
        .find(|place| {
            let inside = place.x >= free.x
                && place.y >= free.y
                && place.x + place.width <= free.x + free.width
                && place.y + place.height <= free.y + free.height;
            inside && !touching(*place, target) && !avoid.iter().any(|a| touching(*place, *a))
        })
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
    /// How wide the words are: none, short, and far too long.
    const TEXTS: [f32; 3] = [0.0, 70.0, 5000.0];

    fn inside(inner: Rect, outer: Rect) -> bool {
        inner.x >= outer.x
            && inner.y >= outer.y
            && inner.x + inner.width <= outer.x + outer.width
            && inner.y + inner.height <= outer.y + outer.height
    }

    fn screen() -> Rect {
        Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        }
    }

    #[test]
    fn buttons_never_overlap_or_leave_the_screen() {
        let free = Rect {
            x: -1920,
            ..screen()
        };
        for scale in [1.0, 1.5, 2.0] {
            let corners = [
                first_place(free, scale),
                keep_inside((-9999, -9999), free, scale),
                keep_inside((9999, 9999), free, scale),
            ];
            for at in corners {
                assert!(inside(room(at, scale), free), "{at:?} {scale}");
                for (kind, text) in KINDS.iter().flat_map(|k| TEXTS.map(|t| (*k, t))) {
                    for (resume, held) in [(false, None), (true, None), (true, Some(-1500))] {
                        let bar = bar(kind, text, resume, at, free, scale, held);
                        assert!(inside(bar.area, free), "{kind:?} {at:?} {scale}");
                        assert_eq!(bar.area.height, px(44.0, scale), "always one row");
                        for (i, (_, a)) in bar.buttons.iter().enumerate() {
                            assert!(inside(*a, bar.area), "{kind:?} {at:?} {scale}");
                            for (_, b) in &bar.buttons[i + 1..] {
                                assert!(!touching(*a, *b), "{kind:?} {at:?} {scale}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_bar_is_as_wide_as_its_words_and_in_the_middle() {
        for scale in [1.0, 1.5, 2.0] {
            let at = (800, 300);
            let middle = at.0 + px(CENTRE.0, scale);
            let wide = |kind, text| bar(kind, text, true, at, screen(), scale, None).area;
            for (kind, text) in KINDS.iter().flat_map(|k| TEXTS.map(|t| (*k, t))) {
                let area = wide(kind, text);
                let centre = area.x + area.width / 2;
                assert!((centre - middle).abs() <= 1, "{kind:?} {scale}");
            }
            let (short, long) = (wide(Kind::Busy, 60.0), wide(Kind::Busy, 100.0));
            assert_eq!(long.width - short.width, 40);
        }
    }

    #[test]
    fn stop_stays_under_the_hand_while_the_bar_changes() {
        let at = (800, 300);
        let first = bar(Kind::Busy, 60.0, false, at, screen(), 1.5, None);
        let held = first.area.x + first.area.width;
        for (kind, text) in KINDS[1..].iter().flat_map(|k| TEXTS.map(|t| (*k, t))) {
            let now = bar(kind, text, true, at, screen(), 1.5, Some(held));
            assert_eq!(now.buttons[0], first.buttons[0], "{kind:?} {text}");
        }
    }

    #[test]
    fn the_small_box_never_covers_its_target_or_leaves_the_screen() {
        for scale in [1.0, 1.5, 2.0] {
            let width = pill_width(150.0 * scale, true, scale);
            for (x, y) in [(0, 0), (1840, 0), (0, 1010), (1840, 1010), (900, 500)] {
                let target = Rect {
                    x,
                    y,
                    width: 80,
                    height: 30,
                };
                for above in [true, false] {
                    let place = pill(target, width, &[], screen(), scale, above)
                        .unwrap_or_else(|| panic!("{x} {y} {scale}"));
                    assert!(inside(place, screen()) && !touching(place, target));
                    // With something there, it goes elsewhere.
                    if let Some(other) = pill(target, width, &[place], screen(), scale, above) {
                        assert!(!touching(other, place) && !touching(other, target));
                    }
                }
            }
            // A target as big as the screen leaves no place.
            assert_eq!(pill(screen(), width, &[], screen(), scale, true), None);
        }
        assert_eq!(pill_width(9999.0, false, 1.0), 420);
    }
}
