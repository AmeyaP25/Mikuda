//! What another app plays now, from Windows' own media controls: the same
//! song name and cover Windows shows by its volume. Only read, to be shown.
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::DataReader,
};

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::system::{Media, Playing};

/// A cover bigger than this is not read.
const LARGEST_COVER: u64 = 2 * 1024 * 1024;

/// The song of the app Windows calls current. With `cover`, its picture too.
pub fn now_playing(cover: bool) -> Option<Playing> {
    let manager = Manager::RequestAsync().ok()?.join().ok()?;
    let session = manager.GetCurrentSession().ok()?;
    let about = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let title = about.Title().ok()?.to_string_lossy();
    if title.trim().is_empty() {
        return None;
    }
    let paused = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .is_ok_and(|status| status != Status::Playing);
    let picture = || -> Option<Vec<u8>> {
        let stream = about.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
        let size = stream.Size().ok()?;
        if size == 0 || size > LARGEST_COVER {
            return None;
        }
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
        let loaded = reader.LoadAsync(size as u32).ok()?.join().ok()?;
        let mut bytes = vec![0; loaded as usize];
        reader.ReadBytes(&mut bytes).ok()?;
        Some(bytes)
    };
    Some(Playing {
        title: title.trim().to_owned(),
        artist: about
            .Artist()
            .map(|artist| artist.to_string_lossy().trim().to_owned())
            .unwrap_or_default(),
        cover: if cover { picture() } else { None },
        at: time(&session, paused),
        only_name: false,
        paused,
    })
}

/// Where the song is and how long it is. Windows says where it was when it
/// last looked, so the time since then is added while it plays.
fn time(session: &Session, paused: bool) -> Option<(Duration, Duration)> {
    let line = session.GetTimelineProperties().ok()?;
    let ticks = |t: i64| Duration::from_nanos(u64::try_from(t).unwrap_or(0).saturating_mul(100));
    let start = line.StartTime().ok()?.duration;
    let length = ticks(line.EndTime().ok()?.duration - start);
    if length.is_zero() {
        return None;
    }
    let mut at = ticks(line.Position().ok()?.duration - start);
    if !paused {
        // Windows counts in 100 ns from the year 1601.
        let since_1601 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .saturating_add(Duration::from_secs(11_644_473_600));
        let then = ticks(line.LastUpdatedTime().ok()?.universal_time);
        at += since_1601.saturating_sub(then);
    }
    Some((at.min(length), length))
}

/// Back, pause or play, or next, on the app Windows calls current.
pub fn press(key: Media) -> bool {
    let pressed = || -> Option<bool> {
        let manager = Manager::RequestAsync().ok()?.join().ok()?;
        let session = manager.GetCurrentSession().ok()?;
        let asked = match key {
            Media::Previous => session.TrySkipPreviousAsync(),
            Media::PlayPause => session.TryTogglePlayPauseAsync(),
            Media::Next => session.TrySkipNextAsync(),
        };
        asked.ok()?.join().ok()
    };
    pressed().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    /// By hand, with a song playing: `cargo test real_song -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs a song playing on this PC"]
    fn the_real_song_can_be_read() {
        let playing = super::now_playing(true).expect("a song plays");
        println!(
            "{} by {} ({} bytes of cover, paused: {})",
            playing.title,
            playing.artist,
            playing.cover.as_ref().map_or(0, Vec::len),
            playing.paused
        );
        assert!(!playing.title.is_empty());
    }
}
