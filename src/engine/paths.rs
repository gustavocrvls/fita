//! Where fita keeps its files.
//!
//! **Portable mode:** if a folder named `fita-data` sits next to the
//! executable (next to `fita.app` on macOS), everything — settings,
//! history and the unpacked tools — lives in it, e.g. on a USB stick.
//! Otherwise the usual per-user folders are used.

use std::path::PathBuf;

pub const PORTABLE_DIR_NAME: &str = "fita-data";
/// The app used to be called baixavideo; its folders are moved over once.
const OLD_NAME: &str = "baixavideo";

fn project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("", "", "fita")
}

/// The `fita-data` folder next to the app, if it exists.
pub fn portable_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut dir = exe.parent()?.to_path_buf();
    // Inside a macOS bundle (`fita.app/Contents/MacOS/fita`),
    // look next to the bundle instead.
    if dir.ends_with("Contents/MacOS") {
        dir = dir.parent()?.parent()?.parent()?.to_path_buf();
    }
    let portable = dir.join(PORTABLE_DIR_NAME);
    move_old(&dir.join(format!("{OLD_NAME}-data")), &portable);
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

/// Settings, history and updated tools. Overridable with `FITA_DATA_DIR`.
/// macOS: `~/Library/Application Support/fita`, Windows: `%APPDATA%\fita\data`,
/// Linux: `~/.local/share/fita`.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("FITA_DATA_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(dir) = portable_dir() {
        return dir;
    }
    let dir = project_dirs()
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("fita-data"));
    if let Some(old) = old_project_dirs() {
        move_old(old.data_dir(), &dir);
    }
    dir
}

/// The unpacked yt-dlp / ffmpeg / qjs. Overridable with `FITA_CACHE_DIR`.
/// macOS: `~/Library/Caches/fita`, Windows: `%LOCALAPPDATA%\fita\cache`,
/// Linux: `~/.cache/fita`; `fita-data/cache` in portable mode.
pub fn cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("FITA_CACHE_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(dir) = portable_dir() {
        return dir.join("cache");
    }
    if let Some(old) = old_project_dirs() {
        // Only unpacked tools: unpacked again on demand, so just delete.
        let _ = std::fs::remove_dir_all(old.cache_dir());
    }
    project_dirs()
        .map(|d| d.cache_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("fita"))
}

fn old_project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("", "", OLD_NAME)
}

/// Renames `old` to `new` if `old` exists and `new` doesn't yet (settings
/// and history from before the rename). Best effort.
fn move_old(old: &std::path::Path, new: &std::path::Path) {
    if old.is_dir() && !new.exists() {
        if let Some(parent) = new.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::rename(old, new);
    }
}
