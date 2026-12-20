//! A sound file made into plain sound with macOS's own decoder, so M4A from a
//! video needs no other program. One channel, at the file's own rate.

use std::{ffi::c_void, path::Path, ptr};

use objc2_core_foundation::CFURL;

use super::sound::{Format, SAMPLE};

/// Most seconds read: longer videos are cut here.
const LONGEST_SECONDS: usize = 2 * 60 * 60;
/// Frames read at a time.
const FRAMES: u32 = 16 * 1024;
const WHY: &str = "macOS could not read the video's sound.";

type File = *mut c_void;

/// macOS's list of buffers, with the one that is needed here.
#[repr(C)]
struct Buffers {
    count: u32,
    first: Buffer,
}

#[repr(C)]
struct Buffer {
    channels: u32,
    size: u32,
    data: *mut c_void,
}

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn ExtAudioFileOpenURL(address: &CFURL, file: *mut File) -> i32;
    fn ExtAudioFileGetProperty(file: File, what: u32, size: *mut u32, data: *mut c_void) -> i32;
    fn ExtAudioFileSetProperty(file: File, what: u32, size: u32, data: *const c_void) -> i32;
    fn ExtAudioFileRead(file: File, frames: *mut u32, buffers: *mut Buffers) -> i32;
    fn ExtAudioFileDispose(file: File) -> i32;
}

struct Open(File);

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: opened by us, and closed once.
        unsafe { ExtAudioFileDispose(self.0) };
    }
}

pub fn decode(file: &Path, stop: &dyn Fn() -> bool) -> Result<(Vec<f32>, u32), String> {
    let address = CFURL::from_file_path(file).ok_or(WHY)?;
    let mut opened = ptr::null_mut();
    // SAFETY: the address and the place for the answer live through the call.
    if unsafe { ExtAudioFileOpenURL(&address, &mut opened) } != 0 || opened.is_null() {
        return Err(WHY.into());
    }
    let open = Open(opened);

    let mut format = Format::plain(0);
    let mut size = size_of::<Format>() as u32;
    // SAFETY: the answer is one format, and it has room for it.
    let status = unsafe {
        ExtAudioFileGetProperty(
            open.0,
            u32::from_be_bytes(*b"ffmt"),
            &mut size,
            ptr::from_mut(&mut format).cast(),
        )
    };
    let (rate, channels) = (format.rate(), format.channels());
    if status != 0 || !(1..=384_000).contains(&rate) || !(1..=64).contains(&channels) {
        return Err(WHY.into());
    }

    let wanted = Format::floats(rate, channels);
    // SAFETY: a whole format, read during the call.
    let status = unsafe {
        ExtAudioFileSetProperty(
            open.0,
            u32::from_be_bytes(*b"cfmt"),
            size_of::<Format>() as u32,
            ptr::from_ref(&wanted).cast(),
        )
    };
    if status != 0 {
        return Err(WHY.into());
    }

    let longest = LONGEST_SECONDS * rate as usize;
    let mut piece = vec![0.0_f32; (FRAMES * channels) as usize];
    let mut sound = Vec::new();
    while sound.len() < longest {
        if stop() {
            return Err("Stopped.".into());
        }
        let mut frames = FRAMES;
        let mut buffers = Buffers {
            count: 1,
            first: Buffer {
                channels,
                size: piece.len() as u32 * SAMPLE,
                data: piece.as_mut_ptr().cast(),
            },
        };
        // SAFETY: the buffer has room for `frames` frames of the format set
        // above, and lives through the call.
        if unsafe { ExtAudioFileRead(open.0, &mut frames, &mut buffers) } != 0 {
            return Err(WHY.into());
        }
        if frames == 0 {
            break;
        }
        let read = (frames * channels) as usize;
        for frame in piece[..read].chunks_exact(channels as usize) {
            sound.push(frame.iter().sum::<f32>() / channels as f32);
        }
    }
    sound.truncate(longest);
    Ok((sound, rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A WAV of 16-bit numbers.
    fn wav(rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
        let data = samples.len() as u32 * 2;
        let mut bytes = Vec::new();
        bytes.extend(b"RIFF");
        bytes.extend((36 + data).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16_u32.to_le_bytes());
        bytes.extend(1_u16.to_le_bytes());
        bytes.extend(channels.to_le_bytes());
        bytes.extend(rate.to_le_bytes());
        bytes.extend((rate * u32::from(channels) * 2).to_le_bytes());
        bytes.extend((channels * 2).to_le_bytes());
        bytes.extend(16_u16.to_le_bytes());
        bytes.extend(b"data");
        bytes.extend(data.to_le_bytes());
        bytes.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
        bytes
    }

    #[test]
    fn two_channels_become_one_at_the_same_rate() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a b.wav");
        // Left is half as loud as it can be, right is silent.
        let samples: Vec<i16> = (0..44_100).flat_map(|_| [16_384, 0]).collect();
        std::fs::write(&file, wav(44_100, 2, &samples)).unwrap();
        let (sound, rate) = decode(&file, &|| false).unwrap();
        assert_eq!((sound.len(), rate), (44_100, 44_100));
        assert!(sound.iter().all(|sample| (sample - 0.25).abs() < 0.001));
        assert_eq!(decode(&file, &|| true).unwrap_err(), "Stopped.");
    }

    #[test]
    fn what_is_no_sound_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.m4a");
        std::fs::write(&file, "not a sound").unwrap();
        assert_eq!(decode(&file, &|| false).unwrap_err(), WHY);
        assert!(decode(&dir.path().join("none.m4a"), &|| false).is_err());
    }
}
