## Download

| System | File |
|---|---|
| macOS, Apple Silicon (M1 and newer) | `fita-*-macos-arm64.zip` |
| macOS, Intel | `fita-*-macos-x64.zip` |
| Windows 10/11 (64-bit) | `fita-*-windows-x64.exe` |
| Linux (64-bit) | `fita-*-linux-x64.tar.gz` |

Each file is the whole app: yt-dlp, ffmpeg and QuickJS are built in, nothing else to install.

**First launch.** Fita isn't signed with a paid certificate yet, so the system warns once:
- **macOS:** unzip, move **Fita.app** to Applications and open it. When macOS says it can't verify the developer, go to **System Settings → Privacy & Security** and click **Open Anyway**.
- **Windows:** if SmartScreen appears, click **More info → Run anyway**.
- **Linux:** `tar xzf fita-*-linux-x64.tar.gz && ./fita`

Third-party licenses (ffmpeg is GPL; source links included): see `THIRD_PARTY_NOTICES.md` below.
