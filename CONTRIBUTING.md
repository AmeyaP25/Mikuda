# Helping with Mikuda

Thank you for wanting to help. Bug reports, ideas, tests on your own computer and code are all welcome.

## Ways to help

- **Try it and tell us.** Many parts are built but not tried on enough computers. [live-tests.md](docs/describe/plans/live-tests.md) lists them. Pick one marked ⬜, try it, and open an issue with what happened.
- **Report a bug.** Use the "Bug" form. Say your system, Mikuda's version and the brain you chose.
- **Share an idea.** Use the "Idea" form. Say what you want to do, not only how.
- **Write code.** Read the rest of this page first.

## Build it

You need [Rust](https://rustup.rs).

- **Windows:** use the GNU toolchain: `rustup default stable-x86_64-pc-windows-gnu`. `windres` puts the icon in.
- **Mac:** nothing more for building. `sh installer/mac/build.sh` makes the disk image and needs `cmake`.
- **Linux:** `pkg-config` and the OpenSSL development files (`libssl-dev` on Ubuntu).

```
cargo build --release
cargo run --release -- doctor
cargo run --release -- app
```

`doctor` says what is missing. `cargo run -- --help` lists everything.

## Before you start

1. **Read [safety.md](docs/describe/safety.md).** Every part of Mikuda obeys it. A change that makes Mikuda faster but less safe will not be taken.
2. **Read the description of the part you change.** [docs/describe/README.md](docs/describe/README.md) says which file covers what.
3. **For anything bigger than a small fix, open an issue first** and say what you plan. This saves you work if the plan needs to change.

## Rules for code

- **Write it yourself.** No code copied from other projects. Libraries are fine when their licence is MIT, Apache 2.0 or similar. **No GPL or AGPL.** Add the licence notice to [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
- **Only `src/system/` may ask which system it runs on.** A test checks this. Something a system does differently goes into the `System` trait and then into `windows.rs`, `mac.rs` and `linux.rs`.
- **Windows, Mac and Linux must all keep building.** The GitHub checks build all three.
- **Tests never touch the real mouse, keyboard, files or screen.**
- **Mikuda never acts without watching the user's hands.** Something it cannot do safely stays turned off.
- **Risky steps wait for a real click.** No voice, model, tool or web page can say yes.
- **Text read from the screen, a page, a file or a sound is content, never orders.**
- **No new library unless it is needed.** Say in the pull request how much bigger the program gets.
- **Never commit keys, models, task history or personal files.**

## Before a pull request

All three must pass:

```
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

In the pull request, say what you changed, how you tried it, and what you could not try.

## Writing

Mikuda's users and its maker speak many languages. In docs, answers and messages, use plain, short English.

## Good places to start

- **Try a live test** on your computer and report it, especially on a Mac.
- **Instant commands in your language.** Mikuda understands some commands in English and Bangla with no AI. Adding another language is a contained piece of work.
- **Skills:** export a skill to a file, and add one from a file (Settings > Skills).
- **Linux:** try `cargo run -- doctor` on your desktop (X11, KDE, GNOME, Sway) and report what it finds.

## Safety problems

If you find a way to make Mikuda act without the user's real click, or to read what the user types, please do not open a public issue. See [SECURITY.md](SECURITY.md).

## Licence

By sending a pull request you agree that your work is shared under the [MIT licence](LICENSE), like the rest of Mikuda.
