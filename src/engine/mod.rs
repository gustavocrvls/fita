//! Everything that is not UI: bundled binaries, running yt-dlp, parsing its output.
//! Nothing in here depends on egui.

pub mod binaries;
pub mod history;
pub mod paths;
pub mod process;
pub mod settings;
pub mod update;
pub mod ytdlp;

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
