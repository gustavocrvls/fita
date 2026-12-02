# Third-party notices

Fita bundles the following programs and fonts. They are unmodified official
builds, embedded in the app and unpacked to its cache folder on first launch.

| Component | Version | License | Source |
|---|---|---|---|
| yt-dlp | 2026.11.23 | Unlicense (public domain); its bundled Python and libraries are listed in yt-dlp's `THIRD_PARTY_LICENSES.txt` | https://github.com/yt-dlp/yt-dlp |
| ffmpeg, ffprobe | 6.1.1 | GPL v3 (static builds with GPL components) | Builds: https://github.com/eugeneware/ffmpeg-static/releases/tag/b6.1.1 · Source code: https://ffmpeg.org/releases/ffmpeg-6.1.1.tar.xz |
| QuickJS-NG | 0.18.0 | MIT | https://github.com/quickjs-ng/quickjs |
| Geist, Geist Mono | 1.9.2 | SIL Open Font License 1.1 (`assets/fonts/OFL-Geist.txt`) | https://github.com/vercel/geist-font |

ffmpeg and ffprobe run as separate programs; Fita does not link against them.
Their full corresponding source code is available at the link above.
