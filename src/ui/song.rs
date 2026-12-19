//! The song another app plays, made ready to show: its name and a small,
//! square cover. Only shown on this PC, never sent anywhere.
use std::{fmt, sync::Arc};

use image::imageops::FilterType;
use tiny_skia::{ColorU8, Pixmap};

use crate::system::Playing;

/// How big the cover is kept, in pixels. Shown at most about 40 points.
const COVER: u32 = 96;

/// A song's cover, square and small. Two are the same when they are the
/// same picture, so the bar does not compare pixels every frame.
#[derive(Clone)]
pub struct Cover(pub Arc<Pixmap>);

impl PartialEq for Cover {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl fmt::Debug for Cover {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Cover({}x{})", self.0.width(), self.0.height())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub cover: Option<Cover>,
    pub paused: bool,
}

impl Song {
    /// From what the system said. `before` is the last song: its cover is
    /// kept when it is the same song, so the picture is read only once.
    pub fn new(playing: Playing, before: Option<&Song>) -> Self {
        let same = before.filter(|b| b.title == playing.title && b.artist == playing.artist);
        let cover = match (playing.cover.as_deref(), same) {
            (Some(bytes), _) => cover(bytes),
            (None, Some(before)) => before.cover.clone(),
            (None, None) => None,
        };
        Self {
            title: playing.title,
            artist: playing.artist,
            cover,
            paused: playing.paused,
        }
    }

    /// Whether this is the same song as `playing`, so its cover need not be
    /// read again.
    pub fn same(&self, title: &str, artist: &str) -> bool {
        self.title == title && self.artist == artist
    }
}

/// A PNG or JPEG cover, cut square from its middle and made small.
pub fn cover(bytes: &[u8]) -> Option<Cover> {
    let picture = image::load_from_memory(bytes).ok()?;
    let square = picture
        .resize_to_fill(COVER, COVER, FilterType::Triangle)
        .to_rgba8();
    let mut pixels = Pixmap::new(square.width(), square.height())?;
    for (to, from) in pixels.pixels_mut().iter_mut().zip(square.pixels()) {
        let [r, g, b, a] = from.0;
        *to = ColorU8::from_rgba(r, g, b, a).premultiply();
    }
    Some(Cover(Arc::new(pixels)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let picture = image::RgbaImage::from_fn(width, height, |x, _| {
            image::Rgba([if x < width / 2 { 255 } else { 0 }, 40, 90, 255])
        });
        let mut bytes = std::io::Cursor::new(Vec::new());
        picture
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn a_cover_is_made_square_and_small_and_nonsense_is_none() {
        let cover = cover(&png(640, 360)).unwrap();
        assert_eq!((cover.0.width(), cover.0.height()), (COVER, COVER));
        assert!(super::cover(b"not a picture").is_none());
    }

    #[test]
    fn the_same_song_keeps_its_cover_without_reading_it_again() {
        let playing = |title: &str, cover: bool| Playing {
            title: title.into(),
            artist: "Band".into(),
            cover: cover.then(|| png(64, 64)),
            paused: false,
        };
        let first = Song::new(playing("Paper Lanterns", true), None);
        assert!(first.cover.is_some());
        let again = Song::new(playing("Paper Lanterns", false), Some(&first));
        assert_eq!(again.cover, first.cover);
        let next = Song::new(playing("Another", false), Some(&first));
        assert!(next.cover.is_none());
        assert!(first.same("Paper Lanterns", "Band"));
    }
}
