# App icon

`fita.svg` is the source. The other files are generated from it
with `scripts/icons.sh` (needs `rsvg-convert` from librsvg and macOS' `iconutil`):

- `fita.icns`: macOS app bundle (`scripts/package.sh`)
- `fita.ico`: Windows `.exe` icon (`build.rs`), 16–256 px
- `fita-256.png`: window/taskbar icon at runtime (`src/main.rs`)
