//! User settings, stored as JSON in the data folder.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::ytdlp::{
    AudioFormat, Common, Container, FormatPreset, Subtitles, DEFAULT_MUSIC_TEMPLATE,
    DEFAULT_TEMPLATE, MP3_BITRATES,
};

/// The quality pre-selected after a lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    #[default]
    Best,
    Height(u32),
    /// Audio only, in [`Settings::audio_format`]. (Older versions had
    /// separate "mp3" and "m4a" values.)
    #[serde(alias = "mp3", alias = "m4a")]
    Audio,
}

impl Quality {
    pub fn preset(self, audio: AudioFormat) -> FormatPreset {
        match self {
            Self::Best => FormatPreset::Best,
            Self::Height(h) => FormatPreset::MaxHeight(h),
            Self::Audio => FormatPreset::Audio(audio),
        }
    }
}

pub const BROWSERS: &[&str] = &[
    "brave", "chrome", "chromium", "edge", "firefox", "opera", "safari", "vivaldi",
];

pub const MAX_PARALLEL: u8 = 5;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `None`: the system Downloads folder.
    pub output_dir: Option<PathBuf>,
    pub default_quality: Quality,
    pub container: Container,
    pub filename_template: String,
    pub max_parallel: u8,
    pub subtitles: Subtitles,
    pub subtitle_langs: String,
    pub embed_metadata: bool,
    pub embed_thumbnail: bool,
    /// One of [`BROWSERS`], or `None`.
    pub cookies_from_browser: Option<String>,
    /// Empty: no proxy.
    pub proxy: String,
    pub language: crate::i18n::Language,
    pub appearance: Appearance,
    // Music (audio-only downloads)
    pub audio_format: AudioFormat,
    /// See [`MP3_BITRATES`]; 0 is the best variable bitrate.
    pub mp3_bitrate: u32,
    /// Artist and title from the video, "Artist - Song" file names.
    pub music_tags: bool,
    pub music_template: String,
    /// Check for a new yt-dlp at most once a day and install it.
    pub auto_update_ytdlp: bool,
}

/// Dark or light colors.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    /// Follow the system.
    #[default]
    System,
    Dark,
    Light,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            output_dir: None,
            default_quality: Quality::Best,
            container: Container::Mp4,
            filename_template: DEFAULT_TEMPLATE.into(),
            max_parallel: 3,
            subtitles: Subtitles::Off,
            subtitle_langs: "en.*".into(),
            embed_metadata: true,
            embed_thumbnail: true,
            cookies_from_browser: None,
            proxy: String::new(),
            language: crate::i18n::Language::Auto,
            appearance: Appearance::System,
            audio_format: AudioFormat::Mp3,
            mp3_bitrate: 0,
            music_tags: true,
            music_template: DEFAULT_MUSIC_TEMPLATE.into(),
            auto_update_ytdlp: true,
        }
    }
}

impl Settings {
    pub fn path(data_dir: &Path) -> PathBuf {
        data_dir.join("settings.json")
    }

    /// Loads settings, falling back to defaults if the file is missing or unreadable.
    pub fn load(data_dir: &Path) -> Self {
        fs::read(Self::path(data_dir))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .map(Self::sanitized)
            .unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) -> io::Result<()> {
        let json = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        write_atomic(&Self::path(data_dir), &json)
    }

    /// Fixes values a hand-edited file could break.
    fn sanitized(mut self) -> Self {
        self.max_parallel = self.max_parallel.clamp(1, MAX_PARALLEL);
        if self.filename_template.trim().is_empty() {
            self.filename_template = DEFAULT_TEMPLATE.into();
        }
        if self.music_template.trim().is_empty() {
            self.music_template = DEFAULT_MUSIC_TEMPLATE.into();
        }
        if !MP3_BITRATES.contains(&self.mp3_bitrate) {
            self.mp3_bitrate = 0;
        }
        if self
            .cookies_from_browser
            .as_deref()
            .is_some_and(|b| !BROWSERS.contains(&b))
        {
            self.cookies_from_browser = None;
        }
        self
    }

    pub fn common(&self) -> Common {
        Common {
            cookies_from_browser: self.cookies_from_browser.clone(),
            proxy: Some(self.proxy.trim().to_string()).filter(|p| !p.is_empty()),
        }
    }
}

/// Writes via a temporary file + rename, so a crash never leaves half a file.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("baixavideo-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn round_trips_and_defaults() {
        let dir = temp_dir("settings");
        assert_eq!(
            Settings::load(&dir),
            Settings::default(),
            "missing file → defaults"
        );

        let s = Settings {
            default_quality: Quality::Height(720),
            container: Container::Mkv,
            cookies_from_browser: Some("firefox".into()),
            proxy: " socks5://h:1 ".into(),
            ..Settings::default()
        };
        s.save(&dir).unwrap();
        let loaded = Settings::load(&dir);
        assert_eq!(loaded, s);
        assert_eq!(loaded.common().proxy.as_deref(), Some("socks5://h:1"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tolerates_partial_and_bad_values() {
        let dir = temp_dir("settings-bad");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            Settings::path(&dir),
            r#"{"max_parallel": 99, "filename_template": "  ", "cookies_from_browser": "netscape", "unknown": 1}"#,
        )
        .unwrap();
        let s = Settings::load(&dir);
        assert_eq!(s.max_parallel, MAX_PARALLEL);
        assert_eq!(s.filename_template, DEFAULT_TEMPLATE);
        assert_eq!(s.cookies_from_browser, None);
        assert_eq!(s.container, Container::Mp4, "missing fields use defaults");

        // Older "mp3"/"m4a" qualities become the single audio choice.
        fs::write(
            Settings::path(&dir),
            r#"{"default_quality": "m4a", "mp3_bitrate": 123}"#,
        )
        .unwrap();
        let s = Settings::load(&dir);
        assert_eq!(s.default_quality, Quality::Audio);
        assert_eq!(s.mp3_bitrate, 0);

        fs::write(Settings::path(&dir), "not json").unwrap();
        assert_eq!(Settings::load(&dir), Settings::default());
        let _ = fs::remove_dir_all(&dir);
    }
}
