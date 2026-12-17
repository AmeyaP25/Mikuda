# Finished files, ours and checked

Checked on 2026-12-18. The Rust files were built together in an empty project on Windows: 29 tests pass, and 3 that touch the real computer or write pictures were not run. They are **not** wired to anything yet. Add each in the phase that needs it.

| File | What it is | Phase | Changed for the move |
|---|---|---|---|
| `src/open_windows.rs` | List, switch, minimize, maximize and close windows | N2 | Names |
| `src/character/art.rs` | The blue cloud and cream head | N3 | Nothing |
| `src/character/face.rs` | Eyes for each mood, portrait, jumping dots | N3 | Three drawing helpers left out, see below |
| `src/character/motion.rs` | Bounce, float, turning cloud | N3 | Cut out of a bigger file |
| `src/local_model.rs` | Finds a model and runs llama.cpp | N4 | Names |
| `src/hotkey.rs` | The talk key | N5 | Names |
| `src/heard.rs` | Was it meant for Mikuda: name, stop, bye, echo | N5 | Sound and Whisper parts left out |
| `src/words.rs` | Makes text speakable, cuts it into sentences | N5 | Names |
| `src/voice_process.rs` | Runs Kokoro in its own process. Fits sherpa-onnx 2.0.4 only | N5 | Names |
| `src/instant_words.rs` | Understands commands with no model | N6 | Only understanding. Doing it is written new |
| `src/file_requests.rs` | Understands file requests, reads the selection | N6 | Names |
| `src/actions.rs`, `src/actions/bin.rs` | Zip, rename, move, recycle, pictures, undo | N6 | `asks()` now says plainly if Confirm is needed |
| `src/timers.rs` | Timers and reminders | N6 | Names |
| `src/single.rs` | One Mikuda at a time | N1 or N6 | Names |
| `build.rs`, `assets/mikuda.rc`, `assets/mikuda.ico` | The program's icon. Needs `windres`; without it the program builds with no icon | N1 | Nothing |
| `run.bat` | Opens and closes Mikuda | N6 | Folder |
| `assets/mikuda.png`, `assets/mikuda-character.png` | Pictures of the character | N3 | Nothing |

## To know

- `face.rs` needs `shapes.rs` with `fill`, `line` and `round`. They are described in character-and-bar.md section 8. Until they exist, the eyes are not drawn.
- `actions.rs`: **`asks()` must be obeyed.** Only the safety part can show Confirm, so every plan goes through it.
- Files are for Windows. On Mac and Linux several need another inside.
- Libraries used: cosmic-text, image, reqwest, tiny-skia, tokio, url, uuid, windows-sys. Their licenses are MIT or Apache, except tiny-skia, which is BSD (3 clauses). That is fine too: keep its notice.
- The face was compiled, but not drawn again after it was cut out. Compare it with `assets/mikuda.png` in N3.
