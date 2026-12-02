//! Where baixavideo keeps its files.

use std::path::PathBuf;

/// Per-user cache folder, used for the unpacked yt-dlp / ffmpeg / qjs.
/// macOS: `~/Library/Caches/baixavideo`, Windows: `%LOCALAPPDATA%\baixavideo\cache`,
/// Linux: `~/.cache/baixavideo`. Overridable with `BAIXAVIDEO_CACHE_DIR`.
pub fn cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("BAIXAVIDEO_CACHE_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    directories::ProjectDirs::from("", "", "baixavideo")
        .map(|d| d.cache_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("baixavideo"))
}
