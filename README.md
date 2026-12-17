# Mikuda

A floating voice assistant for the desktop, for Windows, then Mac and Linux.

**It is at the very start.** Seeing, clicking and typing are written for Windows, but not yet tried on a real computer, so they are off outside the `try` commands. It cannot hear or speak yet.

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

## Plans

- [What Mikuda will be](docs/describe/README.md)
- [Phases and progress](docs/describe/plans/roadmap.md)

## License

Not chosen yet.
