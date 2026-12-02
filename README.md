# baixavideo

A standalone, cross-platform (Windows / macOS / Linux) video downloader with a native Rust GUI ([egui](https://github.com/emilk/egui)), powered by [yt-dlp](https://github.com/yt-dlp/yt-dlp).

One executable per OS, with nothing to install: yt-dlp, ffmpeg and a JavaScript runtime (QuickJS-NG) are built into it.

See [PLAN.md](PLAN.md) for the roadmap.

## Development

Requires [Rust](https://rustup.rs) (stable).

```sh
cargo run              # run the app in debug mode
cargo build --release  # optimized build
cargo clippy           # lint
cargo fmt              # format
```

## Legal

You are responsible for complying with copyright law and the terms of service of the sites you download from. baixavideo does not bypass DRM.
