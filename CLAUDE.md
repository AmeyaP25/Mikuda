# Mikuda

A floating voice assistant for the desktop. Windows first, then Mac and Linux. Written from zero, in Rust.

## Read first

- `docs/describe/README.md`: what each description covers.
- `docs/describe/safety.md`: every part obeys it.
- `docs/describe/plans/roadmap.md`: phases, tracker and log. Read what your phase lists.
- `docs/moved/README.md`: finished files, and the phase that adds each.

## The user

Answer in plain, short English. Say what you understood before you code something big. Writing a plan is not permission to build.

## Clean rules

1. Never open the old version's folder, its repository, or an old chat about it.
2. No code copied from any other project. Normal libraries are fine if MIT, Apache or similar. No GPL or AGPL. Keep their notices.
3. The files in `docs/moved` are ours and checked. Use them as they are, or change them freely.
4. The old project's name never appears here. Say "the old version".

## Work rules

- One phase at a time. Say what you understood, build, show the user how to try it, update the roadmap, stop.
- Tick a roadmap item when it is built and its unit tests pass, and name the live test that checks it. `live-tests.md` says what was tested live: ✅ passed, ❌ failed, ⏭ skipped, ⬜ not tried. A phase is ✅ only when its live tests pass. Write in the log what was not tested.
- Never weaken safety for speed.
- Commit when a piece works. Ask before the first push. Never commit keys, task history, models or personal files.
- Tests never touch the real mouse, keyboard, files or screen.
- Windows first, but Mac and Linux must keep building.

## Before a commit

```
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## The code

- `src/system/` is the only place that may ask which system it is on. A test checks this. Add what a phase needs to the `System` trait, then to `windows.rs`, `mac.rs` and `linux.rs`.
- A file from `docs/moved` that has `cfg(windows)` inside goes under `src/system/`.
- `Abilities` stays "no" until the thing is built and tested. Without watching the user, Mikuda never acts.
- No library is added before a phase needs it. Note in the roadmap log what it adds to the program's size.
- On Windows use the GNU toolchain. `windres` puts the icon in; without it the program has none.
