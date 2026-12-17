//! Monitors, places on them, and pictures of them. Everything is in real pixels.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }

    pub fn middle(self) -> (i32, i32) {
        (self.x + self.width / 2, self.y + self.height / 2)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monitor {
    /// Stays the same while the monitors do not change.
    pub id: String,
    /// Its place among all monitors. It can be left of or above 0,0.
    pub area: Rect,
    /// Dots per inch. 96 is 100%.
    pub dpi: u32,
}

impl Monitor {
    /// The place of a point given as parts of the picture, from 0 to 1.
    pub fn place(&self, x: f32, y: f32) -> (i32, i32) {
        let along = |part: f32, size: i32| ((part * size as f32) as i32).min(size - 1);
        (
            self.area.x + along(x, self.area.width),
            self.area.y + along(y, self.area.height),
        )
    }

    /// The part of the picture a place is at.
    pub fn part(&self, x: i32, y: i32) -> (f32, f32) {
        (
            (x - self.area.x) as f32 / self.area.width as f32,
            (y - self.area.y) as f32 / self.area.height as f32,
        )
    }
}

pub fn on_a_screen(monitors: &[Monitor], x: i32, y: i32) -> bool {
    monitors.iter().any(|monitor| monitor.area.contains(x, y))
}

/// Four bytes for each pixel, row by row.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

/// Never print what is on the screen.
impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture {}x{}", self.width, self.height)
    }
}

impl Picture {
    #[cfg(test)]
    pub fn plain(width: i32, height: i32, shade: u8) -> Self {
        Self {
            width,
            height,
            pixels: vec![shade; (width * height * 4) as usize],
        }
    }

    /// Protected video and some login screens come out like this.
    #[allow(dead_code)] // Mac and Linux cannot capture yet.
    pub fn is_black(&self) -> bool {
        self.pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[..3] == [0, 0, 0])
    }
}

/// How much one colour may differ before the screen counts as changed.
const SAME_COLOUR: u8 = 8;

/// Whether two pictures of one monitor match inside `area`, which is counted
/// from the picture's top left.
pub fn same_inside(before: &Picture, after: &Picture, area: Rect) -> bool {
    if before.width != after.width || before.height != after.height {
        return false;
    }
    let left = area.x.clamp(0, before.width) as usize;
    let right = (area.x + area.width).clamp(0, before.width) as usize;
    let top = area.y.clamp(0, before.height) as usize;
    let bottom = (area.y + area.height).clamp(0, before.height) as usize;
    let row = before.width as usize * 4;
    (top..bottom).all(|y| {
        let span = y * row + left * 4..y * row + right * 4;
        before.pixels[span.clone()]
            .iter()
            .zip(&after.pixels[span])
            .all(|(a, b)| a.abs_diff(*b) <= SAME_COLOUR)
    })
}

/// Windows wants 0 to 65535 across all monitors together. Aim at the middle of
/// the pixel, or big screens end up one pixel off.
#[allow(dead_code)] // Used by the Windows side.
pub fn absolute(place: i32, start: i32, size: i32) -> i32 {
    let size = i64::from(size.max(1));
    ((i64::from(place - start) * 2 + 1) * 65536 / (size * 2)) as i32
}
