//! Every state, to look at: on the screen, or written to a picture. Nothing is
//! clicked or typed.

use std::{f32::consts::TAU, fs, path::Path, time::Duration};

use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

use super::{
    Shown, Ui, View,
    draw::{self, Arrow, Words, Writer},
    layout::{self, Kind},
    wording,
};
use crate::{
    character::face::{Face, Mood, character},
    guard::{Drawing, Shape},
    screen::Rect,
    system::System,
};

const EACH: Duration = Duration::from_secs(4);

const STATES: [Mood; 10] = [
    Mood::Idle,
    Mood::Listening,
    Mood::Editing,
    Mood::Thinking,
    Mood::Working,
    Mood::Asking,
    Mood::Paused,
    Mood::Error,
    Mood::Done,
    Mood::Stopped,
];

/// One state, with the character at `at`.
fn view(mood: Mood, at: (i32, i32), s: f32, time: Duration) -> View {
    let px = |points: f32| (points * s) as i32;
    let mut words = Words {
        kind: Kind::Busy,
        mood,
        main: String::new(),
        small: String::new(),
        seconds: None,
        typed: String::new(),
        resume: false,
        beat: 0,
    };
    match mood {
        Mood::Idle => {}
        Mood::Listening => words.main = wording::LISTENING.into(),
        Mood::Editing => {
            words.kind = Kind::Typing;
            words.typed = "Write বাংলা and 😀 in Notepad".into();
        }
        Mood::Thinking => {
            words.main = wording::THINKING.into();
            words.beat = (time.as_millis() % 1100 * 1000 / 1100) as u16;
        }
        Mood::Working => words.main = wording::WORKING.into(),
        Mood::Asking => {
            words.kind = Kind::Asking;
            words.main = wording::ASKING.into();
            words.small = "Delete 3 files".into();
            words.seconds = Some(8);
        }
        Mood::Paused => {
            words.kind = Kind::Paused;
            words.main = wording::PAUSED.into();
            words.resume = true;
        }
        Mood::Error => {
            words.kind = Kind::Message;
            words.main = "The screen changed, so I did not do it.".into();
            words.resume = true;
        }
        Mood::Done => words.main = wording::DONE.into(),
        Mood::Stopped => {
            words.kind = Kind::Stopped;
            words.main = wording::STOPPED.into();
        }
    }

    let spot = (at.0 - px(150.0), at.1 + px(20.0));
    let mut arrow = Arrow {
        mood,
        trail: Vec::new(),
        ring: None,
        glow: (time.as_millis() % 1600) as f32 / 1600.0,
        solid: 1.0,
    };
    let mut outline = None;
    let tip = match mood {
        Mood::Working => {
            // A small circle, so the trail can be seen.
            let turn = |back: f32| {
                let angle = (time.as_secs_f32() - back) * TAU / 1.6;
                (
                    (angle.cos() * 40.0 * s) as i32,
                    (angle.sin() * 25.0 * s) as i32,
                )
            };
            let now = turn(0.0);
            arrow.trail = (0..10)
                .rev()
                .map(|i| {
                    let then = turn(i as f32 * 0.012);
                    (then.0 - now.0, then.1 - now.1)
                })
                .collect();
            arrow.ring = Some((time.as_millis() % 800) as f32 / 800.0);
            Some((spot.0 + now.0, spot.1 + now.1))
        }
        Mood::Asking => {
            let area = Rect {
                x: spot.0 - px(90.0),
                y: spot.1 - px(10.0),
                width: px(90.0),
                height: px(34.0),
            };
            outline = Some(area);
            Some((area.x + area.width, area.y + area.height))
        }
        Mood::Thinking | Mood::Paused | Mood::Error | Mood::Done => Some(spot),
        _ => None,
    };
    View {
        mood,
        words: (mood != Mood::Idle).then_some(words),
        cursor: tip.map(|tip| Shown {
            tip,
            arrow,
            outline,
            blue: false,
        }),
    }
}

/// Show the next state on the real screen. False once the X was clicked.
pub fn frame(ui: &mut Ui, time: Duration) -> bool {
    let now = ui.system.now();
    ui.panel.lock().beat = now;
    ui.look_around(now);
    ui.stage.pump();
    for touch in ui.system.touches() {
        ui.demo_touch(touch);
    }
    ui.drag();
    if ui.closed {
        return false;
    }
    let step = (time.as_millis() / EACH.as_millis()) as usize;
    let shown = view(STATES[step % STATES.len()], ui.at, ui.scale, time);
    ui.render(&shown);
    true
}

fn put(on: &mut Pixmap, picture: &Pixmap, at: (i32, i32)) {
    on.draw_pixmap(
        at.0,
        at.1,
        picture.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}

/// One state on one background.
fn cell(writer: &mut Writer, mood: Mood, shade: (u8, u8, u8), s: f32) -> Option<Pixmap> {
    let px = |points: f32| (points * s) as i32;
    let free = Rect {
        x: 0,
        y: 0,
        width: px(470.0),
        height: px(230.0),
    };
    let mut cell = Pixmap::new(free.width as u32, free.height as u32)?;
    cell.fill(Color::from_rgba8(shade.0, shade.1, shade.2, 255));
    let at = (px(173.0), px(15.0));
    let shown = view(mood, at, s, Duration::from_millis(520));
    if let Some(words) = &shown.words {
        let mut place = layout::bar(words.kind, at, free, s);
        place
            .buttons
            .retain(|(b, _)| *b != layout::Button::Resume || words.resume);
        let bar = draw::bar(Some(writer), words, &place, s)?;
        put(&mut cell, &bar, (place.area.x, place.area.y));
    }
    let room = layout::room(at, s);
    let mut body = Pixmap::new(room.width as u32, room.height as u32)?;
    let centre = (layout::CENTRE.0 * s, layout::CENTRE.1 * s);
    let face = Face {
        beat: 130,
        ..Face::default()
    };
    character(&mut body, centre, layout::CLOUD * s, mood, face, s);
    put(&mut cell, &body, at);
    if let Some(cursor) = &shown.cursor {
        if let Some(area) = cursor.outline {
            let line = draw::outline(area.width, area.height, s, !cursor.blue)?;
            let edge = (draw::OUTLINE_EDGE * s) as i32;
            put(&mut cell, &line, (area.x - edge, area.y - edge));
        }
        let arrow = draw::cursor(&cursor.arrow, s)?;
        let half = arrow.width() as i32 / 2;
        put(
            &mut cell,
            &arrow,
            (cursor.tip.0 - half, cursor.tip.1 - half),
        );
    }
    Some(cell)
}

/// An answer on the bar, and every kind of drawing.
fn answer(writer: &mut Writer) -> Option<Pixmap> {
    let s = 1.5;
    let free = Rect {
        x: 0,
        y: 0,
        width: 1100,
        height: 860,
    };
    let mut sheet = Pixmap::new(free.width as u32, free.height as u32)?;
    sheet.fill(Color::from_rgba8(225, 228, 232, 255));
    let one = |shape, from, to, words: &str| Drawing {
        shape,
        from,
        to,
        words: words.into(),
    };
    let list = [
        one(Shape::Circle, (60, 60), (220, 160), ""),
        one(Shape::Box, (280, 60), (460, 160), ""),
        one(Shape::Arrow, (140, 330), (330, 190), ""),
        one(
            Shape::Words,
            (60, 360),
            (60, 360),
            "Click here to save. বাংলা 😀",
        ),
    ];
    let (pixels, at) = draw::drawings(Some(writer), &list, s)?;
    put(&mut sheet, &pixels, at);
    // Show only and Guide point at a thing: blue, or amber when risky.
    for (i, (name, risky)) in [("Compose", false), ("Send", true)].into_iter().enumerate() {
        let area = Rect {
            x: 60 + i as i32 * 260,
            y: 560,
            width: 150,
            height: 48,
        };
        let mut button = Pixmap::new(area.width as u32, area.height as u32)?;
        button.fill(Color::from_rgba8(255, 255, 255, 255));
        put(&mut sheet, &button, (area.x, area.y));
        let label = Drawing {
            shape: Shape::Words,
            from: (area.x + 12, area.y + 8),
            to: (area.x + 12, area.y + 8),
            words: name.into(),
        };
        if let Some((pixels, at)) = draw::drawings(Some(writer), &[label], 1.0) {
            put(&mut sheet, &pixels, at);
        }
        let line = draw::outline(area.width, area.height, s, risky)?;
        let edge = (draw::OUTLINE_EDGE * s) as i32;
        put(&mut sheet, &line, (area.x - edge, area.y - edge));
        let arrow = draw::cursor(
            &Arrow {
                mood: Mood::Thinking,
                trail: Vec::new(),
                ring: None,
                glow: 0.3,
                solid: 1.0,
            },
            s,
        )?;
        let half = arrow.width() as i32 / 2;
        put(
            &mut sheet,
            &arrow,
            (area.x + area.width - half, area.y + area.height - half),
        );
    }
    for (row, text) in [
        "I typed hello in Notepad.",
        "The invoice is in your Downloads folder. It is from 3 December and the amount is 42 \
         euros. Shall I open it, or do you want me to move it to your Documents folder first?",
        "2/3 Your turn: Click \"Compose\"",
    ]
    .into_iter()
    .enumerate()
    {
        let mut words = view(Mood::Done, (0, 0), s, EACH).words?;
        words.kind = Kind::Reply;
        words.main = text.into();
        let place = layout::bar(Kind::Reply, (850, row as i32 * 200), free, s);
        let bar = draw::bar(Some(writer), &words, &place, s)?;
        put(&mut sheet, &bar, (place.area.x, place.area.y));
    }
    Some(sheet)
}

/// Every state beside each other, on a light and a dark background.
pub fn pictures(system: &dyn System, folder: &str) -> Result<(), String> {
    let failed = || "I could not write the pictures.".to_string();
    let mut writer = Writer::new(system.font());
    let mut sheet: Option<Pixmap> = None;
    for (row, mood) in STATES.iter().enumerate() {
        for (column, shade) in [(250, 250, 250), (14, 15, 18)].into_iter().enumerate() {
            let cell = cell(&mut writer, *mood, shade, 1.5).ok_or_else(failed)?;
            let (width, height) = (cell.width(), cell.height());
            if sheet.is_none() {
                sheet = Pixmap::new(width * 2, height * STATES.len() as u32);
            }
            let sheet = sheet.as_mut().ok_or_else(failed)?;
            put(
                sheet,
                &cell,
                (column as i32 * width as i32, row as i32 * height as i32),
            );
        }
    }
    let file = Path::new(folder).join("mikuda-states.png");
    fs::create_dir_all(folder).map_err(|_| failed())?;
    sheet
        .ok_or_else(failed)?
        .save_png(&file)
        .map_err(|_| failed())?;
    println!("Wrote {}", file.display());
    let file = Path::new(folder).join("mikuda-answer.png");
    answer(&mut writer)
        .ok_or_else(failed)?
        .save_png(&file)
        .map_err(|_| failed())?;
    println!("Wrote {}", file.display());
    Ok(())
}
