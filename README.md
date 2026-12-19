# Mikuda

A floating voice assistant for the desktop. Say it or type it, and Mikuda does it on your own computer, while you watch.

**This is a beta, for Windows 10 and 11.** Daily commands and work with Claude Code have been tried on a real computer. Many other parts are built and pass their unit tests, but have not been tried enough: the [live tests](docs/describe/plans/live-tests.md) say which. Mac and Linux can build the program, but it cannot see or control the screen there yet.

## Install

Get the installer from [mikuda.ferdousmikdad.com](https://mikuda.ferdousmikdad.com). It needs no administrator. The beta is not signed, so Windows may warn about it. How to use Mikuda is in the [docs](https://mikuda.ferdousmikdad.com/docs).

The voice is a separate download of 564 MB: in the first setup, or in Settings > Voice, press Download under "Get the voice". Then quit Mikuda and open it again.

## What leaves your computer

- With a cloud brain (Claude, Codex, Gemini), your request, and text and pictures of your screen, go to that company. With a local model, or with no brain, they stay on your computer.
- Your voice is turned into text on your computer. Only if you choose Sarvam for Bangla does your voice go to Sarvam.
- Private mode blocks every cloud service.

Deleting, paying and sending wait for your own click or key. Touching the mouse pauses Mikuda, and Esc twice stops it. All the rules are in [safety.md](docs/describe/safety.md).

## Build it yourself

You need [Rust](https://rustup.rs). On Windows use the GNU toolchain. On Linux you also need `pkg-config` and the OpenSSL development files (`libssl-dev`).

```
cargo build --release
cargo run --release -- app
cargo run --release -- doctor
```

`doctor` says what is missing. On Windows you can also double-click `run.bat`: once opens Mikuda, again closes it. The app window needs Microsoft's WebView2, which Windows 11 has; without it, the window opens in Microsoft Edge.

To try one part at a time:

```
cargo run --release -- try instant
cargo run --release -- try voice
cargo run --release -- brain claude-code
cargo run --release -- try brain
cargo run --release -- try background
```

`try instant` and `try brain` use your real mouse and keyboard. `cargo run -- --help` lists everything.

To make the Windows installer, with [NSIS](https://nsis.sourceforge.io) 3 installed, and then the website with the installer in it:

```
powershell -NoProfile -ExecutionPolicy Bypass -File installer\build.ps1
node site/build.cjs
```

## Plans

- [What Mikuda will be](docs/describe/README.md)
- [Phases and progress](docs/describe/plans/roadmap.md)

## License

MIT, see [LICENSE](LICENSE). The libraries Mikuda uses and their notices are in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
