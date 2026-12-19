//! What another app plays now, from Windows' own media controls: the same
//! song name and cover Windows shows by its volume. Only read, to be shown.
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::DataReader,
};

use crate::system::Playing;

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
        paused,
    })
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
