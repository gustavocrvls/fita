# baixavideo — Project Plan

A cross-platform (Windows / macOS / Linux) desktop app for downloading videos and audio. It's written in **Rust** with a native GUI (**egui**) and powered by **[yt-dlp](https://github.com/yt-dlp/yt-dlp)**.

---

## 1. Goals

- Paste a URL, see what's there (title, thumbnail, duration, available formats), and download it.
- Choose video quality / audio-only (MP3/M4A) and the output folder.
- Run several downloads at once and see live progress (%, speed, ETA) for each.
- Support playlists.
- **Fully standalone:** **one executable file** per OS. No installer, no admin rights, and no runtimes or libraries to install (no Python, no ffmpeg, no VC++ redistributable, no GTK, no browser engine). Double-click it and it runs.

**Not in v1:** browser extension, accounts/login flows beyond cookie import, video editing, scheduling.

---

## 2. Key technical decisions

| Topic | Decision | Why |
|---|---|---|
| Language | Rust (stable, 2021+ edition) | Native binary per OS, no runtime, small and fast |
| GUI | **`eframe` / `egui`** | Draws its own UI with the GPU, so no system UI toolkit or browser engine is needed. Simple to build with (the UI is redrawn each frame from app state), mature, and has good cross-platform support. Iced was the alternative: nicer default look, but more boilerplate |
| Rendering backend | `glow` (OpenGL), with `wgpu` as a fallback option | `glow` gives the smallest binary and works on old hardware |
| yt-dlp | **Embed** the official standalone yt-dlp binary inside the executable (`include_bytes!`) and run it as a child process | yt-dlp is a Python program. Its standalone builds have Python built in, so the user installs nothing |
| ffmpeg | **Embed** a static ffmpeg build (from `yt-dlp/FFmpeg-Builds`, or a slimmer audio/video-only build) | yt-dlp needs ffmpeg to merge best video + best audio and to convert to MP3 |
| JavaScript runtime | **Embed QuickJS-NG (`qjs`, ≥ 0.12.0, ~1–2 MB)** | yt-dlp needs an outside JS runtime to solve YouTube's challenges ([EJS wiki](https://github.com/yt-dlp/yt-dlp/wiki/EJS)). The challenge-solver scripts are already inside the official yt-dlp binaries, but the runtime is not. Supported runtimes are Deno (default, but ~40+ MB), Node ≥ 22, QuickJS / QuickJS-NG, and Bun (deprecated). QuickJS-NG versions before 0.12.0 can take minutes per video, so pin ≥ 0.12.0. If it's too slow in practice, switch to Deno ≥ 2.3.0 (the full `deno` binary, not `denort`) |
| Background work | Standard threads + `std::sync::mpsc` channels (no async runtime) | Each download is one thread reading the child process's stdout. Simple, and nothing extra to pull in |
| HTTP (thumbnails, optional yt-dlp update) | `ureq` with `rustls` | Pure-Rust TLS, so there's no OpenSSL dependency on Linux |
| File dialogs | `rfd` with the `xdg-portal` feature | Native dialogs on Windows/macOS. On Linux it uses the desktop portal instead of linking GTK |
| Settings & history | `serde` + JSON files | Saved in `baixavideo-data/` next to the executable when that folder can be written to (portable). Otherwise saved in the OS config folder (`directories` crate) |
| Other crates | `serde_json` (parse yt-dlp output), `sha2` (verify binaries), `open` (open file/folder), `notify-rust` (notifications), `image` (thumbnails), `thiserror`/`anyhow` | |
| Tests | `cargo test` (unit) + manual smoke tests on clean VMs | |

### How "one file" works

1. **Build time:** `cargo xtask fetch-binaries --target <triple>` downloads the yt-dlp, ffmpeg and QuickJS-NG (`qjs`) binaries for that target, checks them against the published SHA-256 sums, and saves them in `vendor/<triple>/` (git-ignored). The app's `build.rs` reads them in with `include_bytes!`.
2. **First run, or after an app update:** the app writes the embedded binaries to a cache folder (`<data dir>/bin/<app-version>/`), sets them as executable on macOS/Linux, and checks their hash. On later runs it only checks that they're there and match the hash, then reuses them.
3. **Runtime:** it runs them with `std::process::Command`, never through a shell, so a URL can never inject commands.

### How yt-dlp is used

- **Getting info:** `yt-dlp -J --no-warnings <url>` → JSON → `serde` structs (`VideoInfo`, `PlaylistInfo`, `Format`).
- **Always passed:** `--no-js-runtimes --js-runtimes quickjs:<path-to-qjs> --ffmpeg-location <path>`. `--no-js-runtimes` stops a Deno/Node the user happens to have installed from taking priority, so the app behaves the same everywhere. `--remote-components` is never needed, because the official binaries already include the EJS scripts.
- **Downloading:** `yt-dlp --newline --progress-template "download:%(progress)j" -f <format> -o <template> <url>`. A worker thread reads stdout line by line, parses the progress JSON, and sends `DownloadEvent`s to the UI over a channel, then calls `ctx.request_repaint()`.
- **Cancelling:** kill the child process (the whole process tree on Windows, since yt-dlp starts ffmpeg), then delete leftover `.part` files.
- **Updating yt-dlp (optional, off by default):** an "Update yt-dlp" button in Settings downloads the newest release, verifies its checksum, and saves it in the data folder. The app then prefers that copy, and "Reset to bundled version" goes back. Nothing ever updates automatically.

---

## 3. Architecture

```
┌──────────────────────── UI thread (eframe / egui) ────────────────────────┐
│  App state ── URL bar · preview card · format picker · download list ·    │
│               settings · history                                          │
│  logic(): drain event channel → update state · ui(): draw                 │
└──────────────▲───────────────────────────────────────────┬────────────────┘
               │ mpsc::Receiver<AppEvent>                  │ Command (GetInfo, Download, Cancel…)
┌──────────────┴──────────────── core (no UI code) ────────▼────────────────┐
│  binaries   – extract/verify embedded yt-dlp + ffmpeg, resolve paths      │
│  ytdlp      – build argv, spawn, parse JSON + progress lines              │
│  queue      – concurrency limit, item states, retry, cancel               │
│  worker     – one thread per active download / info request               │
│  settings   – load/save JSON, portable vs. OS data dir                    │
│  history    – finished downloads                                          │
└────────────────────────────────────┬──────────────────────────────────────┘
                                     │ std::process::Command
                              yt-dlp  +  ffmpeg  (extracted from the exe)
```

The `core` module never touches egui, so it can be unit tested, and swapping the GUI library later stays possible.

### Planned folder structure

```
baixavideo/
├── Cargo.toml
├── build.rs                  # embeds vendor/<target>/ binaries, Windows icon/manifest
├── src/
│   ├── main.rs               # #![windows_subsystem = "windows"], start eframe
│   ├── app.rs                # App struct, eframe::App impl, event draining
│   ├── ui/
│   │   ├── url_bar.rs
│   │   ├── preview.rs
│   │   ├── format_picker.rs
│   │   ├── downloads.rs
│   │   ├── settings.rs
│   │   └── history.rs
│   ├── core/
│   │   ├── binaries.rs       # extract + verify embedded binaries
│   │   ├── ytdlp/
│   │   │   ├── args.rs       # pure fn: options -> Vec<OsString> (unit tested)
│   │   │   ├── progress.rs   # pure fn: line -> Option<Progress> (unit tested)
│   │   │   ├── info.rs       # serde types for -J output
│   │   │   └── errors.rs     # map yt-dlp stderr to friendly errors
│   │   ├── queue.rs
│   │   ├── worker.rs
│   │   ├── settings.rs
│   │   └── history.rs
│   └── i18n/                 # pt-BR + en strings
├── xtask/                    # cargo xtask fetch-binaries / dist
├── vendor/<target-triple>/   # yt-dlp + ffmpeg (git-ignored, filled by xtask)
├── assets/                   # icon, fonts
├── .github/workflows/release.yml
└── PLAN.md
```

---

## 4. Features by milestone

### M0 — Scaffold (½ day)
- [x] Cargo project with `eframe` 0.38, `xtask` workspace member
- [x] `rustfmt`, `clippy` (clean with `-D warnings`), `.gitignore`, README, `git init`
- [x] Empty egui window opens on macOS (Windows/Linux checked in CI, M5)

### M1 — yt-dlp plumbing (1–2 days)
- [ ] `cargo xtask fetch-binaries`: download yt-dlp + static ffmpeg + QuickJS-NG (≥ 0.12.0, renamed to `qjs`/`qjs.exe`) for a target triple and verify SHA-256
- [ ] Test YouTube downloads with QuickJS-NG and measure how long the challenge solving takes; switch to Deno if it's too slow
- [ ] `build.rs` + `core::binaries`: embed them, extract to the versioned cache folder, `chmod +x`, check the hash, show the versions
- [ ] `core::ytdlp::info`: `get_info(url) -> Result<Info>`
- [ ] `core::worker`: run a download, stream `Progress` events, cancel handle
- [ ] Windows: start child processes with `CREATE_NO_WINDOW` so no console window flashes up
- [ ] Unit tests for `args.rs`, `progress.rs`, `info.rs` (using saved JSON fixtures)

### M2 — Core UI (2–3 days)
- [ ] URL bar (paste + Enter; optionally read the clipboard when the window gets focus)
- [ ] Preview card: thumbnail (fetched on a worker thread), title, uploader, duration
- [ ] Format picker: presets ("Best", 1080p, 720p, "Audio – MP3", "Audio – M4A") plus an "Advanced" table of raw formats
- [ ] Output folder picker (`rfd`), with the OS Downloads folder as the default
- [ ] Download list: progress bar, speed, ETA, size, status, cancel / retry / open file / show in folder

### M3 — Queue, playlists, settings (2 days)
- [ ] `core::queue` with configurable parallel downloads (default 3)
- [ ] Playlists: list the entries with checkboxes and "select all"; each one becomes its own queue item
- [ ] Settings: default folder, default format, filename template, concurrency, subtitles, embed thumbnail/metadata, cookies from browser (`--cookies-from-browser`), proxy
- [ ] Portable data folder detection (next to the exe if writable, otherwise the OS data dir)
- [ ] History screen (saved), "clear history"
- [ ] Optional "Update yt-dlp" / "Reset to bundled" button

### M4 — Polish (1–2 days)
- [ ] Clear error messages (unsupported URL, private video, geo-blocked, needs login, no network)
- [ ] Light/dark theme following the OS (`eframe` reports the system theme)
- [ ] Bundle a font that covers accents and CJK/emoji in video titles. egui's default font doesn't cover everything
- [ ] i18n: Portuguese (pt-BR) + English
- [ ] System notification when a download finishes
- [ ] Window/taskbar icon, Windows `.exe` icon via `build.rs` (`winres`)

### M5 — Packaging & release (1–2 days)
- [ ] Release profile: `opt-level = "z"` or `3`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`
- [ ] **Windows:** static CRT (`-C target-feature=+crt-static`) so no VC++ redistributable is needed → `baixavideo-<ver>-windows-x64.exe` (+ arm64)
- [ ] **macOS:** universal binary (`lipo` of x86_64 + aarch64) wrapped in a `.app` (`cargo-bundle` or a small xtask script) → `baixavideo-<ver>-macos.zip`
- [ ] **Linux:** build on an older Ubuntu (e.g. 20.04 container) so it runs on older glibc versions → `baixavideo-<ver>-linux-x64` (a plain binary; optionally also an AppImage)
- [ ] GitHub Actions matrix (windows-latest, macos-latest, ubuntu) → upload to GitHub Releases
- [ ] Smoke test each build on a clean VM with nothing installed
- [ ] Code signing: Apple Developer ID + notarization; Windows certificate (optional at first)

**Rough total: about 2 weeks of focused work for a solid v1** (add a few days if you're new to Rust or egui).

---

## 5. Platform gotchas to handle

- **Windows:** use `#![windows_subsystem = "windows"]` (no console window) and `CREATE_NO_WINDOW` on child processes. To cancel, kill the process tree with `taskkill /T /F` or a Job Object. Watch for Unicode and long paths in filenames.
- **macOS:** an unsigned app from the internet is blocked by Gatekeeper (the user right-clicks → Open the first time). Notarizing fixes it, but notarization requires the extracted yt-dlp/ffmpeg to be signed too. Sign them before embedding. Downloads to protected folders may trigger permission prompts.
- **Linux:** the binary needs a desktop with X11 or Wayland and OpenGL drivers. Every desktop system has these, so it's not something the user installs. `rfd` with `xdg-portal` avoids a GTK dependency. Build against an old glibc for wide compatibility.
- **Architecture:** embed arm64 binaries for Apple Silicon and Windows/Linux ARM builds.
- **Antivirus:** an exe that writes other executables to disk can look suspicious to antivirus. Use only official yt-dlp/ffmpeg releases, verify their hashes, and sign the app.
- **Filenames:** safe default `-o "%(title)s [%(id)s].%(ext)s"`, with `--restrict-filenames` as an option.

---

## 6. Risks

| Risk | Mitigation |
|---|---|
| Sites break yt-dlp often, and the embedded copy gets old | Release new app versions regularly; the optional "Update yt-dlp" button covers the gaps |
| Antivirus flags the extracted binaries | Use official releases only, verify hashes, code-sign the app and the binaries |
| File size (app ~10 MB + yt-dlp ~15–35 MB + ffmpeg ~30–80 MB + qjs ~2 MB ≈ **60–125 MB**; ~40 MB more if Deno is needed) | The price of being fully standalone. Use a slimmer ffmpeg build and embed only the current target's binaries |
| egui looks less "native" than OS widgets | Customize the theme (spacing, fonts, colors) in M4 |
| Legal / terms of service | Show a notice in the app that users are responsible for following copyright law and each site's terms; never bypass DRM |

---

## 7. Next step

Start **M0**: create the cargo project and an empty egui window. Then do **M1**: `fetch-binaries` + `core::binaries` + `core::ytdlp`, tested against a few public URLs, before building the UI.
