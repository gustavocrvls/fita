//! Integration with the desktop: folders, file dialogs, opening files.

use baixavideo::tr;
use std::{
    path::{Path, PathBuf},
    process::Command,
    thread,
};

/// The user's Downloads folder (falls back to home, then the current folder).
pub fn default_download_dir() -> PathBuf {
    directories::UserDirs::new()
        .and_then(|d| {
            d.download_dir()
                .map(Path::to_path_buf)
                .or_else(|| Some(d.home_dir().to_path_buf()))
        })
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Native "choose folder" dialog. Blocks until the user closes it.
pub fn pick_folder(start: &Path) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(tr!("Save downloads to", "Salvar downloads em"))
        .set_directory(start)
        .pick_folder()
}

/// Opens a file with its default app.
pub fn open_file(path: &Path) {
    let _ = open::that_detached(path);
}

/// Shows the file selected in Finder / Explorer (Linux: opens its folder).
pub fn reveal_in_folder(path: &Path) {
    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("open");
        cmd.arg("-R").arg(path);
        run_detached(cmd);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("explorer");
        // explorer needs exactly `/select,"<path>"`, which Rust's own quoting can't produce.
        cmd.raw_arg(format!("/select,\"{}\"", path.display()));
        run_detached(cmd);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(dir) = path.parent() {
            let _ = open::that_detached(dir);
        }
    }
}

/// Runs a command without blocking the UI (and reaps it when it exits).
#[allow(dead_code)] // unused on Linux
fn run_detached(mut cmd: Command) {
    thread::spawn(move || {
        let _ = cmd.status();
    });
}
