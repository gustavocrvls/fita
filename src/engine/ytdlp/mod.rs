//! Running yt-dlp and understanding its output.

pub mod args;
pub mod error;
pub mod info;
pub mod progress;
mod run;

pub use args::{
    AudioFormat, Common, Container, DownloadOptions, FormatPreset, Subtitles,
    DEFAULT_MUSIC_TEMPLATE, DEFAULT_TEMPLATE, MP3_BITRATES, MP4_COMPATIBLE_MAX_HEIGHT,
};
pub use error::YtDlpError;
pub use info::{Entry, Format, MediaInfo};
pub use progress::Progress;
pub use run::{fetch_info, start_download, version, DownloadEvent, DownloadHandle};
