# Fita — Project Plan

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
| Rendering backend | `wgpu` (eframe 0.38's default: Metal / DirectX 12 / Vulkan) | `glow` (OpenGL) is an option if very old hardware turns out to matter |
| yt-dlp | **Embed** the official yt-dlp **folder build** (`yt-dlp_macos.zip`, `yt-dlp_win.zip`, `yt-dlp_linux.zip`, …) and run it as a child process | yt-dlp is a Python program. Its standalone builds have Python built in, so the user installs nothing. Measured in M1: the one-file builds unpack themselves on every run, and macOS re-scans them each time (**~20 s per call**). The folder build is unpacked once and starts in **0.3 s** |
| ffmpeg | **Embed** static ffmpeg + ffprobe 6.1.1 from [eugeneware/ffmpeg-static](https://github.com/eugeneware/ffmpeg-static) (b6.1.1) | yt-dlp needs ffmpeg to merge best video + best audio and to convert to MP3. One source for every OS (yt-dlp/FFmpeg-Builds has no macOS builds). Windows ARM uses the x64 build through emulation. These builds are **GPL**: ship their license and a source link (M5) |
| JavaScript runtime | **Embed QuickJS-NG 0.18.0 (`qjs`, ~1–2 MB)**. Measured in M1: YouTube's challenge takes **~2.8 s**, fast enough, so no Deno | yt-dlp needs an outside JS runtime to solve YouTube's challenges ([EJS wiki](https://github.com/yt-dlp/yt-dlp/wiki/EJS)). The challenge-solver scripts are already inside the official yt-dlp binaries, but the runtime is not. Supported runtimes are Deno (default, but ~40+ MB), Node ≥ 22, QuickJS / QuickJS-NG, and Bun (deprecated). QuickJS-NG versions before 0.12.0 can take minutes per video, so pin ≥ 0.12.0. If it's too slow in practice, switch to Deno ≥ 2.3.0 (the full `deno` binary, not `denort`) |
| Background work | Standard threads + `std::sync::mpsc` channels (no async runtime) | Each download is one thread reading the child process's stdout. Simple, and nothing extra to pull in |
| HTTP (thumbnails, optional yt-dlp update) | `ureq` with `rustls` | Pure-Rust TLS, so there's no OpenSSL dependency on Linux |
| File dialogs | `rfd` with the `xdg-portal` feature | Native dialogs on Windows/macOS. On Linux it uses the desktop portal instead of linking GTK |
| Settings & history | `serde` + JSON files | Saved in `fita-data/` next to the executable when that folder can be written to (portable). Otherwise saved in the OS config folder (`directories` crate) |
| Other crates | `serde_json` (parse yt-dlp output), `sha2` (verify binaries), `open` (open file/folder), `notify-rust` (notifications), `image` (thumbnails), `thiserror`/`anyhow` | |
| Tests | `cargo test` (unit) + manual smoke tests on clean VMs | |

### How "one file" works

1. **Build time:** `cargo xtask fetch-binaries [--target <triple> | --all]` downloads yt-dlp (zip), ffmpeg, ffprobe and qjs for that target. Each file is pinned to an exact release and SHA-256 in `xtask/src/manifest.rs`. They're saved compressed in `vendor/<triple>/` (git-ignored) with a `bundle.tsv` index. **Release** builds embed them with `include_bytes!` (via `build.rs`). **Debug** builds read them from `vendor/` so linking stays fast (`FITA_EMBED=1` to embed anyway). Without `vendor/`, debug builds fall back to tools on `PATH`, and release builds refuse to build.
2. **First run, or after an app update:** the app unpacks them into `<cache>/bin/<bundle-id>/`, where the id comes from the files' hashes. It checks each hash, sets the executable bit, and only then renames the folder into place, so a crash or a second instance never sees half-written files. Folders from older versions are deleted. Later runs just check a `.complete` marker (~0.1 ms). Measured: ~4 s to unpack, plus a one-time ~15 s macOS security scan on the first yt-dlp run, which the app does in the background at startup.
3. **Runtime:** it runs them with `std::process::Command`, never through a shell, so a URL can never inject commands.

### How yt-dlp is used

- **Getting info:** `yt-dlp --dump-single-json --flat-playlist --no-warnings -- <url>` → JSON → `MediaInfo` (formats, or flat playlist entries). ~5.5 s for a YouTube video.
- **Always passed:** `--ignore-config --encoding utf-8 --color never --no-js-runtimes --js-runtimes quickjs:<path-to-qjs> --ffmpeg-location <path>`. `--no-js-runtimes` stops a Deno/Node the user happens to have installed from taking priority, so the app behaves the same everywhere. `--remote-components` is never needed, because the official binaries already include the EJS scripts.
- **Downloading:** `--newline --progress --progress-template "download:[fita:progress]%(progress)j" --progress-template "postprocess:[fita:postprocess]%(progress)j" --print "after_move:[fita:file]%(filepath)s" --no-simulate --no-playlist -P <dir> -o <template> -f <format> -- <url>`. The tags mark our lines. Download progress goes to stdout but post-processing progress goes to **stderr**, so both streams are read and parsed. Events (`Progress`, `PostProcessing`, then exactly one of `Finished`/`Failed`/`Cancelled`) go to a callback; the UI forwards them over a channel and calls `ctx.request_repaint()`.
- **Cancelling:** kill the whole process tree (Unix: the child's own process group; Windows: `taskkill /T /F`), then delete every per-format file and its `.part`/`.part-FragN`/`.ytdl` leftovers. Verified: no files and no processes left behind.
- **URL safety:** the URL always comes after `--`, so even a "URL" starting with `-` can't be read as an option.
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
┌──────────────┴────────────── engine (no UI code) ────────▼────────────────┐
│  binaries   – unpack/verify embedded yt-dlp, ffmpeg, qjs; resolve paths   │
│  ytdlp      – build argv, spawn, parse JSON + progress lines              │
│  queue      – concurrency limit, item states, retry, cancel               │
│  worker     – one thread per active download / info request               │
│  settings   – load/save JSON, portable vs. OS data dir                    │
│  history    – finished downloads                                          │
└────────────────────────────────────┬──────────────────────────────────────┘
                                     │ std::process::Command
                              yt-dlp  +  ffmpeg  (extracted from the exe)
```

The `engine` module (a library crate, `src/lib.rs`) never touches egui, so it can be unit tested, and swapping the GUI library later stays possible.

### Planned folder structure

```
fita/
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
│   ├── lib.rs                # exposes `engine` (also used by examples/)
│   ├── engine/               # no egui in here
│   │   ├── binaries.rs       # unpack + verify embedded binaries
│   │   ├── paths.rs          # cache dir (FITA_CACHE_DIR override)
│   │   ├── process.rs        # spawn without console window, kill process tree
│   │   ├── ytdlp/
│   │   │   ├── args.rs       # pure fn: options -> Vec<OsString> (unit tested)
│   │   │   ├── progress.rs   # pure fn: line -> OutputLine (unit tested)
│   │   │   ├── info.rs       # serde types for --dump-single-json (unit tested)
│   │   │   ├── error.rs      # map yt-dlp stderr to friendly errors (unit tested)
│   │   │   └── run.rs        # version / fetch_info / start_download + cancel
│   │   ├── settings.rs       # M3 (settings.json)
│   │   ├── history.rs        # M3 (history.json)
│   │   └── update.rs         # M3 (optional yt-dlp update)
├── examples/probe.rs         # drive the engine from the terminal (info, download, cancel)
├── xtask/                    # cargo xtask fetch-binaries (manifest.rs pins versions + hashes)
├── vendor/<target-triple>/   # yt-dlp.zip, ffmpeg.gz, ffprobe.gz, qjs.gz, bundle.tsv (git-ignored)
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
- [x] `cargo xtask fetch-binaries`: pinned yt-dlp folder build + static ffmpeg/ffprobe + QuickJS-NG for all 6 targets, SHA-256 verified
- [x] QuickJS-NG on YouTube: ~2.8 s for the challenge, fine, so no Deno
- [x] `build.rs` + `engine::binaries`: embed (release) or reference (debug), unpack to the hash-named cache folder, verify, `chmod +x`
- [x] `engine::ytdlp::fetch_info` → `MediaInfo`
- [x] `engine::ytdlp::start_download`: progress + post-processing events, final file path, cancel with cleanup
- [x] Windows: `CREATE_NO_WINDOW` on child processes (type-checked for Windows; needs a run on real Windows in M5)
- [x] 14 unit tests for `args`, `progress`, `info`, `error`
- [x] `examples/probe.rs`; tested best / MP3 / cancel / error cases on YouTube
- [x] Status bar in the app: prepares binaries in the background and shows versions

### M2 — Core UI (2–3 days)
- [x] URL bar: pasting looks the link up right away; Enter and "Look up" work too. Lookups started before the downloader is ready wait for it; late results from an older lookup are ignored
- [x] Preview card: thumbnail (egui_extras loaders, jpeg/png/webp), title, uploader, duration, site
- [x] Format picker: Best, the video's own heights (up to 6), MP3, M4A, plus an "All formats" table (a video-only pick gets the best audio merged in)
- [x] Output folder picker (`rfd`), with the OS Downloads folder as the default
- [x] Download list: progress bar, %, size, speed, ETA, part N, post-processing step, cancel / retry / open / show in folder / remove / clear finished
- [x] Closing the window cancels running downloads and waits up to 2 s for cleanup (verified: no files or processes left)
- [x] Playlists are shown (title, count, first entries); downloading them is M3
- [x] Debug-only dev mode (`src/dev.rs`): `FITA_DEV_URL` / `_DOWNLOAD` / `_OUTPUT_DIR` / `_SHOTS` drive the UI and save screenshots, used to check every state
- [ ] Not yet clicked by a person: folder dialog, Open, Show in folder, Retry (built and type-checked, but dev mode can't press them)

### M3 — Queue, playlists, settings (2 days)
- [x] Download queue with configurable parallel downloads (default 3, 1–5); queued items can be cancelled, failed ones retried (back to the queue)
- [x] Playlists (and channel tabs): entries with checkboxes, select all/none; each one becomes its own queue item. Checked with a 36-video channel tab at 2 in parallel
- [x] Settings page, saved to `settings.json` on change: folder, default quality, video format (**MP4 by default**, MKV, Original), filename template, parallel downloads, subtitles (off / embedded / files + languages), embed metadata and thumbnail (both on by default), cookies from browser, proxy
- [x] Portable data folder: a `fita-data/` folder next to the exe (next to the `.app` on macOS) turns it on; otherwise the OS data/cache dirs. `FITA_DATA_DIR` / `FITA_CACHE_DIR` override for tests
- [x] History tab (`history.json`, max 1000): search, Open, Show in folder, Download again, Copy link, Remove, Clear (with confirmation)
- [x] "Check for update" / "Use bundled version" for yt-dlp: latest GitHub release, checked against its SHA2-256SUMS, unpacked into `<data>/yt-dlp/<version>/`; only used while newer than the bundled copy
- [x] Automatic yt-dlp update (on by default, Settings checkbox): at most once a day, when the engine is first ready; installs the same verified way and shows "yt-dlp atualizado para X" in the status bar. "Use bundled version" turns it off so a broken release isn't reinstalled. Last check time in `<data>/yt-dlp-last-check`
- [x] Updater checked against the real GitHub release (`cargo test -- --ignored installs_latest`: download, checksum, unpack, run, "already latest", reset)
- [ ] Not yet clicked by a person: the Settings/History buttons dev mode can't press

### Music (added after M3)
- [x] "♫ Música" quality choice with the format next to it: MP3 (best VBR or 320/256/192/128 kbps), M4A and Opus (copied as YouTube serves them), FLAC, WAV
- [x] Artist/title from YouTube Music metadata or "Artist - Song" titles (`--parse-metadata`), "(Official Video)"-style noise removed, files named `Artist - Song.ext` (template editable)
- [x] Cover art cropped to a square JPEG (not for WAV). Checked on a real video in all five formats with ffprobe
- Not done (offered, not chosen): split by chapters, SponsorBlock non-music removal, playlists as numbered albums

### UI restyle (added after M3)
- [x] `src/ui/theme.rs`: Geist for content + Geist Mono for labels, numbers, buttons, tabs and status (embedded, OFL, `assets/fonts/`); near-black palette, hairline borders, square corners, one lime accent (selection, progress, primary button, "done"); numbered section headers, `01 BAIXAR`-style tabs
- Light theme: same layout on warm off-white; lime stays as a fill, a deep olive replaces it for text and thin lines

### M4 — Polish (1–2 days)
- [ ] Clear error messages (unsupported URL, private video, geo-blocked, needs login, no network)
- [x] Light/dark theme following the OS, or forced in Settings → Aparência
- [ ] Bundle a font that covers accents and CJK/emoji in video titles. egui's default font doesn't cover everything
- [x] i18n: Portuguese (pt-BR) + English. `tr!("en", "pt")` next to each string (`src/i18n.rs`), including engine error messages. Settings → Language: Automatic (Portuguese if it is anywhere in the system's language list), Português, English
- [ ] System notification when a download finishes
- [x] Icon: tape unwinding from a reel into a download arrow, lime on near-black (`assets/icon/fita.svg`); window/taskbar icon, macOS `.icns` in the bundle, Windows `.exe` icon via `build.rs` (`winresource`)

### M5 — Packaging & release (1–2 days)
- [ ] Release profile: `opt-level = "z"` or `3`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`
- [ ] **Windows:** static CRT (`-C target-feature=+crt-static`) so no VC++ redistributable is needed → `fita-<ver>-windows-x64.exe` (+ arm64)
- [ ] **macOS:** separate arm64 and x64 builds, each wrapped in a `.app` (`cargo-bundle` or a small xtask script) → `fita-<ver>-macos-arm64.zip` / `-x64.zip`. A universal binary would carry both architectures' embedded ffmpeg (~200 MB)
- [ ] **Linux:** build on an older Ubuntu (e.g. 20.04 container) so it runs on older glibc versions → `fita-<ver>-linux-x64` (a plain binary; optionally also an AppImage)
- [x] GitHub Actions (`.github/workflows/release.yml`): a `v*` tag builds macOS arm64/x64, Windows x64, Linux x64 (ubuntu-22.04), packages with `scripts/package.sh` and publishes a GitHub Release with `THIRD_PARTY_NOTICES.md`
- [ ] Windows/Linux arm64 builds in CI
- [ ] Ship third-party licenses (ffmpeg GPL + source link, yt-dlp Unlicense + its `THIRD_PARTY_LICENSES.txt`, QuickJS-NG MIT, Geist fonts OFL) in an "About" screen and next to the download
- [ ] Smoke test each build on a clean VM with nothing installed
- [ ] Code signing: Apple Developer ID + notarization; Windows certificate (optional at first)

**Rough total: about 2 weeks of focused work for a solid v1** (add a few days if you're new to Rust or egui).

---

## 5. Platform gotchas to handle

- **Windows:** use `#![windows_subsystem = "windows"]` (no console window) and `CREATE_NO_WINDOW` on child processes. To cancel, kill the process tree with `taskkill /T /F` or a Job Object. Watch for Unicode and long paths in filenames.
- **macOS:** an unsigned app from the internet is blocked by Gatekeeper (the user right-clicks → Open the first time). Notarizing fixes it, but notarization requires the extracted yt-dlp/ffmpeg to be signed too. Sign them before embedding. Downloads to protected folders may trigger permission prompts.
- **Linux:** the binary needs a desktop with X11 or Wayland and OpenGL drivers. Every desktop system has these, so it's not something the user installs. `rfd` with `xdg-portal` avoids a GTK dependency. Build against an old glibc for wide compatibility.
- **Architecture:** embed arm64 binaries for Apple Silicon and Windows/Linux ARM builds.
- **App killed while downloading:** a normal close cancels downloads (done in M2). A crash or force-quit still leaves yt-dlp running, because it has its own process group. Consider a Job Object on Windows / `PR_SET_PDEATHSIG` on Linux.
- **Cross-checking from one OS:** thumbnail loading pulls in `ring` (C code), so `cargo clippy --target <other OS>` needs that OS's C toolchain. Check each OS natively in CI (M5).
- **Antivirus:** an exe that writes other executables to disk can look suspicious to antivirus. Use only official yt-dlp/ffmpeg releases, verify their hashes, and sign the app.
- **Filenames:** safe default `-o "%(title)s [%(id)s].%(ext)s"`, with `--restrict-filenames` as an option.

---

## 6. Risks

| Risk | Mitigation |
|---|---|
| Sites break yt-dlp often, and the embedded copy gets old | Release new app versions regularly; the optional "Update yt-dlp" button covers the gaps |
| Antivirus flags the extracted binaries | Use official releases only, verify hashes, code-sign the app and the binaries |
| File size: measured **102 MB** for macOS arm64 (yt-dlp folder 54 MB + ffmpeg 19 MB + ffprobe 19 MB + qjs 0.6 MB, compressed, plus the app). Other targets: ~80–100 MB | The price of being fully standalone. Use a slimmer ffmpeg build and embed only the current target's binaries |
| egui looks less "native" than OS widgets | Customize the theme (spacing, fonts, colors) in M4 |
| Legal / terms of service | Show a notice in the app that users are responsible for following copyright law and each site's terms; never bypass DRM |

---

## 7. Next step

M0–M3 are done. Next is **M4**: polish (a font for emoji/CJK titles, pt-BR, notifications, icon).
