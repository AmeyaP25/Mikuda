# Mikuda

A floating voice assistant for the desktop, for Windows, then Mac and Linux.

**It is at the very start.** Seeing, clicking and typing are written for Windows, but not yet tried on a real computer, so they are off outside the `try` commands. Hearing and speaking are built for Windows, but not yet tried with a real microphone.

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

## Plans

- [What Mikuda will be](docs/describe/README.md)
- [Phases and progress](docs/describe/plans/roadmap.md)

## License

Not chosen yet.
