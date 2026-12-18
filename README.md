# Mikuda

A floating voice assistant for the desktop, for Windows, then Mac and Linux.

**It is at the very start.** Seeing, clicking and typing are written for Windows, but not yet tried on a real computer, so they are off outside the `try` commands. Hearing and speaking are built for Windows, but not yet tried with a real microphone. Instant commands, file actions, timers and the app window are built, but not yet tried on a real computer.

## Try it

You need [Rust](https://rustup.rs).

```
cargo run -- --help
cargo run
```

On Linux you also need `pkg-config` and the OpenSSL development files (`libssl-dev`).

To choose a brain and try it:

```
cargo run --release -- brain
cargo run --release -- brain claude-code
cargo run --release -- try brain
```

`try brain` uses your real mouse and keyboard. Stop it with the Stop button or Esc twice. With Claude, pictures of your screen go to Anthropic. With a local model, nothing leaves your computer.

To try hearing and speaking, without any brain:

```
cargo run --release -- voice
cargo run --release -- try voice
```

Hold Ctrl+Space, speak, and let go. Your sound never leaves your computer. The voice needs files in `%LOCALAPPDATA%\Mikuda`:

- `whisper`: `whisper-server.exe` and its `.dll` files from [whisper.cpp](https://github.com/ggml-org/whisper.cpp/releases/tag/b5907), and the model [`ggml-base.en.bin`](https://huggingface.co/ggerganov/whisper.cpp)
- `voice`: the `.dll` files in `lib` of [sherpa-onnx 2.0.4](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.4), and `model.onnx`, `voices.bin`, `tokens.txt` and `lexicon-us-en.txt` from [kokoro-multi-lang-v1_0](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models). Do not install its `espeak-ng-data` folder (GPL)
- Voice ID, only if you want it: [`3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx`](https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx) (28 MB, Apache-2.0), also in `voice`

To let Mikuda work on web pages while your mouse and keyboard stay free, press "Background" in its window and follow the steps for the Chrome add-on. Then try it without a brain, with Mikuda closed: `cargo run --release -- try background`.

To open Mikuda with its app window, or check what is missing:

```
cargo run --release -- doctor
cargo run --release -- app
```

Or build once with `cargo build --release` and double-click `run.bat`: once opens Mikuda, again closes it. The app window is Microsoft Edge with its own profile, showing a page that only this PC can reach. Clear commands such as "open notepad", "set a timer for 5 minutes" or "zip these" need no brain. To try only those, with no brain at all: `cargo run --release -- try instant`. Deleting, moving and opening programs always wait for your own click on Confirm.

## Plans

- [What Mikuda will be](docs/describe/README.md)
- [Phases and progress](docs/describe/plans/roadmap.md)

## License

MIT, see [LICENSE](LICENSE). The libraries Mikuda uses and their notices are in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
