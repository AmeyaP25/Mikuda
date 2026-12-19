//! A sound file made into plain sound with Windows' own decoder (Media
//! Foundation), so M4A from a video needs no other program. One channel, at
//! the file's own rate.

use std::path::Path;

use windows::{
    Win32::{
        Media::MediaFoundation::{
            IMFSample, MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE,
            MF_MT_SUBTYPE, MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_FIRST_AUDIO_STREAM,
            MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MF_VERSION,
            MFAudioFormat_Float, MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Audio,
            MFSTARTUP_NOSOCKET, MFShutdown, MFStartup,
        },
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
    },
    core::HSTRING,
};

/// Most seconds read: longer videos are cut here.
const LONGEST_SECONDS: usize = 2 * 60 * 60;

struct Started;

impl Drop for Started {
    fn drop(&mut self) {
        // SAFETY: matches the MFStartup that made this.
        let _ = unsafe { MFShutdown() };
    }
}

pub fn decode(file: &Path, stop: &dyn Fn() -> bool) -> Result<(Vec<f32>, u32), String> {
    const WHY: &str = "Windows could not read the video's sound.";
    // SAFETY: plain Media Foundation calls on this thread; every pointer
    // given lives through its call, and a locked buffer is read only within
    // its length and unlocked again.
    unsafe {
        // Already started on this thread is fine too.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET).map_err(|_| WHY)?;
        let _started = Started;
        let reader =
            MFCreateSourceReaderFromURL(&HSTRING::from(file.as_os_str()), None).map_err(|_| WHY)?;
        let stream = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
        let _ = reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
        reader.SetStreamSelection(stream, true).map_err(|_| WHY)?;
        let wanted = MFCreateMediaType().map_err(|_| WHY)?;
        wanted
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
            .map_err(|_| WHY)?;
        wanted
            .SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)
            .map_err(|_| WHY)?;
        reader
            .SetCurrentMediaType(stream, None, &wanted)
            .map_err(|_| WHY)?;
        let got = reader.GetCurrentMediaType(stream).map_err(|_| WHY)?;
        let rate = got
            .GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)
            .map_err(|_| WHY)?;
        let channels = got.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).map_err(|_| WHY)? as usize;
        if rate == 0 || channels == 0 {
            return Err(WHY.into());
        }
        let longest = LONGEST_SECONDS * rate as usize;
        let mut sound = Vec::new();
        while sound.len() < longest {
            if stop() {
                return Err("Stopped.".into());
            }
            let mut flags = 0_u32;
            let mut sample: Option<IMFSample> = None;
            reader
                .ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut sample))
                .map_err(|_| WHY)?;
            if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err(WHY.into());
            }
            if let Some(sample) = sample {
                let buffer = sample.ConvertToContiguousBuffer().map_err(|_| WHY)?;
                let mut data = std::ptr::null_mut();
                let mut length = 0_u32;
                buffer
                    .Lock(&mut data, None, Some(&mut length))
                    .map_err(|_| WHY)?;
                if !data.is_null() {
                    let count = length as usize / size_of::<f32>();
                    let floats = std::slice::from_raw_parts(data.cast::<f32>(), count);
                    for frame in floats.chunks_exact(channels) {
                        sound.push(frame.iter().sum::<f32>() / channels as f32);
                    }
                }
                let _ = buffer.Unlock();
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
        Ok((sound, rate))
    }
}
