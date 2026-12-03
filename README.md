<p align="center">
  <img src="assets/icon/fita-256.png" width="128" alt="Fita icon">
</p>

<h1 align="center">Fita</h1>

<p align="center">
  Download videos and music from YouTube and 1,800+ other sites.<br>
  One app for Windows, macOS and Linux, with nothing else to install.
</p>

![Fita about to download Never Gonna Give You Up](docs/screenshot.png)

Fita is a desktop app built on [yt-dlp](https://github.com/yt-dlp/yt-dlp). It has a native Rust interface ([egui](https://github.com/emilk/egui)), and yt-dlp, ffmpeg and a JavaScript runtime ([QuickJS-NG](https://github.com/quickjs-ng/quickjs)) are built in, so you download one file and it works.

## Features

- **Paste a link, pick a quality, download.** It shows the title, thumbnail and available resolutions first.
- **Playlists and channels:** choose which videos to download.
- **Music mode:** saves MP3, M4A, Opus, FLAC or WAV, with artist and title tags, a square cover image and `Artist - Song` file names.
- **Plays everywhere by default:** MP4 picks H.264 + AAC, so files open in QuickTime, iPhone, TVs and Windows. Choose MKV for 4K/8K.
- **Downloads in parallel**, with a queue and a history you can search and download from again.
- **Extras:** subtitles, embedded metadata and thumbnail, cookies from your browser (for age-restricted or members-only videos), and a proxy.
- **yt-dlp updates itself** once a day, so sites keep working without a new Fita release.
- **Portuguese and English**, plus dark and light themes. Both follow your system by default.

## Download

Get the latest version from the [Releases page](../../releases/latest):

| System | File |
|---|---|
| macOS, Apple Silicon (M1 and newer) | `fita-<version>-macos-arm64.zip` |
| macOS, Intel | `fita-<version>-macos-x64.zip` |
| Windows 10/11 (64-bit) | `fita-<version>-windows-x64.exe` |
| Linux (64-bit, glibc 2.35+: Ubuntu 22.04, Fedora 36, Debian 12 or newer) | `fita-<version>-linux-x64.tar.gz` |

Fita isn't signed with a paid certificate yet, so your system will warn you the first time:

- **macOS:** unzip, move **Fita.app** to Applications and open it. When macOS says it can't verify the developer, go to **System Settings → Privacy & Security** and click **Open Anyway**.
- **Windows:** if SmartScreen appears, click **More info → Run anyway**.
- **Linux:** `tar xzf fita-*-linux-x64.tar.gz && ./fita`

## Where Fita keeps its files

| | macOS | Windows | Linux |
|---|---|---|---|
| Settings and history | `~/Library/Application Support/fita` | `%APPDATA%\fita\data` | `~/.local/share/fita` |
| Unpacked tools (yt-dlp, ffmpeg…) | `~/Library/Caches/fita` | `%LOCALAPPDATA%\fita\cache` | `~/.cache/fita` |

**Portable mode:** create a folder called `fita-data` next to the app (next to `Fita.app` on macOS) and Fita keeps everything inside it, for example on a USB stick.

## Development

You need [Rust](https://rustup.rs) (stable).

```sh
cargo xtask fetch-binaries   # download yt-dlp, ffmpeg, ffprobe and qjs for this machine (pinned SHA-256)
cargo run                    # run the app (debug)
cargo test --workspace       # tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

`fetch-binaries` stores the tools compressed in `vendor/<target>/`. Debug builds read them from there; release builds embed them in the executable. Add `--target <triple>` for another platform, or `--all` for every supported one.

Other scripts:

- `scripts/package.sh <target> <version>`: package a release build (`.app` zip, `.exe` or `.tar.gz`) into `dist/`.
- `scripts/icons.sh`: regenerate the app icons from `assets/icon/fita.svg`. Needs `rsvg-convert` (`brew install librsvg`).

Code layout:

- `src/engine/`: everything that isn't UI (running yt-dlp, settings, history, updates). It's the library crate.
- `src/ui/`: the screens and the theme.
- `src/app.rs`: ties the two together.
- `xtask/`: build helpers.

See [PLAN.md](PLAN.md) for the design and roadmap.

## Releasing

1. Bump `version` in `Cargo.toml` and commit.
2. Tag and push:

   ```sh
   git tag v0.2.0
   git push origin v0.2.0
   ```

GitHub Actions ([`.github/workflows/release.yml`](.github/workflows/release.yml)) then builds and tests on macOS, Windows and Linux, and publishes a GitHub Release with the files above. To make a test build without publishing a release, start the **Release** workflow by hand from the Actions tab.

## Licenses

The bundled programs and fonts keep their own licenses: yt-dlp (Unlicense), ffmpeg (GPL, with source links), QuickJS-NG (MIT) and Geist (OFL). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Legal

You are responsible for following copyright law and the terms of service of the sites you download from. Fita does not bypass DRM.
