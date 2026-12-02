//! Running yt-dlp and understanding its output.

pub mod args;
pub mod error;
pub mod info;
pub mod progress;
mod run;

pub use args::{Common, Container, DownloadOptions, FormatPreset, Subtitles, DEFAULT_TEMPLATE};
pub use error::YtDlpError;
pub use info::{Entry, Format, MediaInfo};
pub use progress::Progress;
pub use run::{fetch_info, start_download, version, DownloadEvent, DownloadHandle};
