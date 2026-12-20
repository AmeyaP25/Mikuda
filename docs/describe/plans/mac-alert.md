# Mac alert: what the Mac still lacks

Written on 2026-12-20, for building on a real Mac. Everything below works on Windows. On the Mac, the shared code already asks for it through the `System` trait, and the Mac answers with the safe default: it says "not built", or does a little less. Nothing here is unsafe now; it is only missing.

Read [mac.md](../mac.md), [safety.md](../safety.md) and the matching live tests first.

## 0. Before building anything: try what is there

The Mac version was built from Windows and never tried on a Mac. **Live tests 143 to 159, 167 and 171 to 177 are all ⬜.** Run them first, in this order:

1. 149: `Mikuda.dmg` opens, and the app starts.
2. 151: the permissions in the setup (Screen Recording, Accessibility, Microphone).
3. 143 to 146: pictures, mouse and keys, and the user's hand taking over. **Esc twice must stop everything.**
4. 147, 148, 155 to 159: windows, names of things, the app list, speaking.
5. 152, 153: microphone, talk key, Whisper.
6. 167, 171 to 177: keys in the Keychain, Finder actions, Voice ID, sign-in, Tab, Background, Dock area.

Write each result in `live-tests.md` (✅, ❌, ⏭) and what went wrong in the roadmap log. Fix what fails before adding new things.

## 1. Missing on the Mac

**2026-12-20: rows 1 to 8 are built on a real Mac, and the song reader (`now_playing`, `media`), which this list had forgotten. Their unit tests pass. None is done yet: live tests 243 to 251 are all ⬜.** What differs from Windows is in [mac.md](../mac.md), section 7.

Each line is a `System` method in `src/system/mod.rs`. Build it in `src/system/mac.rs` (or a file in `src/system/mac/`). The shared code needs no change.

| # | What the user gets | On the Mac now | Method(s) | A way to build it | Live tests |
|---|---|---|---|---|---|
| 1 | **"What is this reel saying?"** heard from the Mac's own sound | Says it cannot; the yt-dlp ways still need 6 | `can_hear_playing`, `hear_playing` | ScreenCaptureKit, already a library here (`objc2-screen-capture-kit`): an `SCStream` with `capturesAudio = true`, `excludesCurrentProcessAudio = true`, `sampleRate = 16000`, `channelCount = 1` (macOS 13 or newer). It uses the Screen Recording permission Mikuda already asks for. Send pieces of `PIECE` samples as `Caught::Sound`, like the microphone | 216 to 218, 220 |
| 2 | **A follow-up needs "Mikuda" while a video plays** | A follow-up never needs the name, as before | `others_playing` | CoreAudio process objects (macOS 14.2 or newer): `kAudioHardwarePropertyProcessObjectList`, then for each `kAudioProcessPropertyPID` (leave out Mikuda's own) and `kAudioProcessPropertyIsRunningOutput`. Older macOS: return false | 214, 215 |
| 3 | **Choose the microphone** in Settings | Always the usual one | `microphones`, and `microphone(device, …)` using the device | CoreAudio: `kAudioHardwarePropertyDevices`, keep those with input streams, name from `kAudioObjectPropertyName`, id from `kAudioDevicePropertyDeviceUID`; open the chosen one with `kAudioOutputUnitProperty_CurrentDevice` | 187 |
| 4 | **Watch mode names files** ("open my last project") | Only apps and web pages are noted, never files | `recent_files` | The front window's `AXDocument` (Accessibility gives the open file's address) is the most exact. Else Spotlight's `kMDItemLastUsedDate`, through `mdfind` with fixed words only. Never read inside a file | 193, 195 |
| 5 | **Find files fast** ("find my cv") | Says it is not built there | `search_folders` | The home folder first, then other disks under `/Volumes` (not Time Machine, not the system disk again). The shared `finder.rs` already leaves out hidden folders, `Library` and caches | 197 to 199 |
| 6 | **Video summary by transcript or sound** (yt-dlp) | Only the Gemini way works | `video_tool`, `decode_sound` | yt-dlp's Mac program is `yt-dlp_macos`, checked against the same SHA-256 list as on Windows. AVFoundation cannot read WebM or Opus, so on the Mac ask yt-dlp for M4A sound (`-f bestaudio[ext=m4a]`), then read it with `AVAudioFile` as one channel of floats | 204 to 206 |
| 7 | **Notch around the real notch** (Settings, Style, Notch) | The notch hangs from the top middle like on Windows, over the menu bar, and may hide behind a MacBook's real notch | a new `System` answer: the real notch's place (`NSScreen.auxiliaryTopLeftArea` and `auxiliaryTopRightArea`) | On a MacBook with a notch: the face in the left wing, the words and Stop in the right wing, the real notch black between them. Without a notch, as on Windows. Above the menu bar needs a window level above it | 227 to 230 |
| 8 | **Music faces** (headphones while a song plays) | Never shown: the Mac says no other sound plays | `others_playing` | Core Audio: whether the default output device is running (`kAudioDevicePropertyDeviceIsRunningSomewhere`), leaving out Mikuda's own sound | 221, 225 |

## 2. Not built on any system yet

These are not Mac problems. Do not build them for the Mac first:

- Figma and Photoshop direct lines (phase 12, S5 and S6). Windows comes first.
- The skill pieces "Watch me" and "Learn an app" (S4).

## 3. Rules while building

- `src/system/` is the only place that asks which system it is. A test checks this.
- `Abilities` stay "no" until the thing is built and tested on a real Mac.
- Tests never touch the real mouse, keyboard, files, screen or speakers. A check on the real Mac is an `#[ignore]` test, run by hand, like `the_real_speakers_can_be_heard` on Windows.
- No new library unless a row needs it, and only MIT, Apache or similar. Note its size in the roadmap log.
- The Mac's own sound and microphone never give an order: commands come only from the user's voice on the microphone, and no sound can ever confirm (`safety.md` section 7).
- Windows and Linux must keep building.

## 4. When a row is done

1. Unit tests pass (`cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`).
2. Its live tests are run on the Mac and marked in `live-tests.md`.
3. Remove "Mac … not built" from the roadmap line and `mac.md`, and strike the row here.
4. A line in the roadmap log: what was built, what was not tested.
