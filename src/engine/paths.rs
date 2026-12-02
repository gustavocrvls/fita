//! Where baixavideo keeps its files.
//!
//! **Portable mode:** if a folder named `baixavideo-data` sits next to the
//! executable (next to `baixavideo.app` on macOS), everything — settings,
//! history and the unpacked tools — lives in it, e.g. on a USB stick.
//! Otherwise the usual per-user folders are used.

use std::path::PathBuf;

pub const PORTABLE_DIR_NAME: &str = "baixavideo-data";

fn project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("", "", "baixavideo")
}

/// The `baixavideo-data` folder next to the app, if it exists.
pub fn portable_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut dir = exe.parent()?.to_path_buf();
    // Inside a macOS bundle (`baixavideo.app/Contents/MacOS/baixavideo`),
    // look next to the bundle instead.
    if dir.ends_with("Contents/MacOS") {
        dir = dir.parent()?.parent()?.parent()?.to_path_buf();
    }
    let portable = dir.join(PORTABLE_DIR_NAME);
    portable.is_dir().then_some(portable)
}

/// Where the portable folder would go (for telling the user how to enable it).
pub fn portable_dir_candidate() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut dir = exe.parent()?.to_path_buf();
    if dir.ends_with("Contents/MacOS") {
        dir = dir.parent()?.parent()?.parent()?.to_path_buf();
    }
    Some(dir.join(PORTABLE_DIR_NAME))
}

/// Settings, history and updated tools. Overridable with `BAIXAVIDEO_DATA_DIR`.
/// macOS: `~/Library/Application Support/baixavideo`, Windows: `%APPDATA%\baixavideo\data`,
/// Linux: `~/.local/share/baixavideo`.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("BAIXAVIDEO_DATA_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(dir) = portable_dir() {
        return dir;
    }
    project_dirs()
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("baixavideo-data"))
}

/// The unpacked yt-dlp / ffmpeg / qjs. Overridable with `BAIXAVIDEO_CACHE_DIR`.
/// macOS: `~/Library/Caches/baixavideo`, Windows: `%LOCALAPPDATA%\baixavideo\cache`,
/// Linux: `~/.cache/baixavideo`; `baixavideo-data/cache` in portable mode.
pub fn cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("BAIXAVIDEO_CACHE_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(dir) = portable_dir() {
        return dir.join("cache");
    }
    project_dirs()
        .map(|d| d.cache_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("baixavideo"))
}
