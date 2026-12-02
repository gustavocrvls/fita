//! The parts of yt-dlp's `--dump-single-json` output that baixavideo uses.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct MediaInfo {
    /// `"video"` (or absent) for a single item; `"playlist"` / `"multi_video"` for lists.
    #[serde(rename = "_type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub id: String,
    pub title: Option<String>,
    pub uploader: Option<String>,
    pub channel: Option<String>,
    /// Seconds.
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub webpage_url: Option<String>,
    pub extractor_key: Option<String>,
    #[serde(default)]
    pub formats: Vec<Format>,
    /// Playlist entries (flat: only basic metadata). Can contain nulls.
    #[serde(default)]
    pub entries: Vec<Option<Entry>>,
    pub playlist_count: Option<u64>,
}

impl MediaInfo {
    pub fn is_playlist(&self) -> bool {
        matches!(self.kind.as_deref(), Some("playlist" | "multi_video"))
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().flatten()
    }

    /// Distinct video heights available, tallest first.
    pub fn heights(&self) -> Vec<u32> {
        let mut heights: Vec<u32> = self
            .formats
            .iter()
            .filter(|f| f.has_video())
            .filter_map(|f| f.height)
            .collect();
        heights.sort_unstable_by(|a, b| b.cmp(a));
        heights.dedup();
        heights
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Format {
    pub format_id: String,
    pub ext: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub filesize: Option<f64>,
    pub filesize_approx: Option<f64>,
    /// Total bitrate, KBit/s.
    pub tbr: Option<f64>,
    pub format_note: Option<String>,
    pub resolution: Option<String>,
    pub protocol: Option<String>,
}

impl Format {
    pub fn has_video(&self) -> bool {
        self.vcodec.as_deref().is_some_and(|c| c != "none")
    }

    pub fn has_audio(&self) -> bool {
        self.acodec.as_deref().is_some_and(|c| c != "none")
    }

    pub fn size(&self) -> Option<u64> {
        self.filesize.or(self.filesize_approx).map(|s| s as u64)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub id: Option<String>,
    pub title: Option<String>,
    pub url: Option<String>,
    pub duration: Option<f64>,
    pub uploader: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_video() {
        let json = r#"{
            "id": "abc", "title": "A video", "uploader": "Someone", "duration": 19,
            "thumbnail": "https://i.example/abc.jpg", "extractor_key": "Youtube",
            "some_unknown_field": {"ignored": true},
            "formats": [
                {"format_id": "140", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "filesize": 300000},
                {"format_id": "137", "ext": "mp4", "height": 1080, "width": 1920, "vcodec": "avc1", "acodec": "none", "filesize_approx": 5000000.5},
                {"format_id": "136", "ext": "mp4", "height": 720, "vcodec": "avc1", "acodec": "none"},
                {"format_id": "18", "ext": "mp4", "height": 360, "vcodec": "avc1", "acodec": "mp4a.40.2"},
                {"format_id": "sb0", "ext": "mhtml", "height": 90, "vcodec": "none", "acodec": "none"}
            ]
        }"#;
        let info: MediaInfo = serde_json::from_str(json).unwrap();
        assert!(!info.is_playlist());
        assert_eq!(info.title.as_deref(), Some("A video"));
        assert_eq!(info.duration, Some(19.0));
        assert_eq!(info.heights(), vec![1080, 720, 360]);
        assert!(info.formats[0].has_audio() && !info.formats[0].has_video());
        assert_eq!(info.formats[1].size(), Some(5_000_000));
    }

    #[test]
    fn parses_flat_playlist() {
        let json = r#"{
            "_type": "playlist", "id": "PL1", "title": "A list", "playlist_count": 2,
            "entries": [
                {"_type": "url", "id": "a", "title": "One", "url": "https://example.com/a", "duration": 10.5},
                null,
                {"_type": "url", "id": "b", "title": "Two", "url": "https://example.com/b"}
            ]
        }"#;
        let info: MediaInfo = serde_json::from_str(json).unwrap();
        assert!(info.is_playlist());
        assert_eq!(info.entries().count(), 2);
        assert!(info.formats.is_empty());
    }
}
