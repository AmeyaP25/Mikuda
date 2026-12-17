# Finished files, ours and checked

Checked on 2026-12-18. The Rust files were built together in an empty project on Windows: 29 tests pass, and 3 that touch the real computer or write pictures were not run. They are **not** wired to anything yet. Add each in the phase that needs it. The voice files are no longer here: N5 moved them to `src/voice` and `src/system/windows`. N6 moved its files the same way: `src/instant/` (words, files, actions, timers), `src/system/windows/` (`bin.rs`, `single.rs`) and `run.bat` to the top folder.

| File | What it is | Phase | Changed for the move |
|---|---|---|---|
| `src/open_windows.rs` | List, switch, minimize, maximize and close windows | N2 | Names |
| `src/character/art.rs` | The blue cloud and cream head | N3 | Nothing |
| `src/character/face.rs` | Eyes for each mood, portrait, jumping dots | N3 | Three drawing helpers left out, see below |
| `src/character/motion.rs` | Bounce, float, turning cloud | N3 | Cut out of a bigger file |
| `src/local_model.rs` | Finds a model and runs llama.cpp | N4 | Names |
| `build.rs`, `assets/mikuda.rc`, `assets/mikuda.ico` | The program's icon. Needs `windres`; without it the program builds with no icon | N1 | Nothing |
| `assets/mikuda.png`, `assets/mikuda-character.png` | Pictures of the character | N3 | Nothing |

## To know

- `face.rs` needs `shapes.rs` with `fill`, `line` and `round`. They are described in character-and-bar.md section 8. Until they exist, the eyes are not drawn.
- Files are for Windows. On Mac and Linux several need another inside.
- Libraries used: cosmic-text, image, reqwest, tiny-skia, tokio, url, uuid, windows-sys. Their licenses are MIT or Apache, except tiny-skia, which is BSD (3 clauses). That is fine too: keep its notice.
- The face was compiled, but not drawn again after it was cut out. Compare it with `assets/mikuda.png` in N3.
