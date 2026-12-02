//! Finished downloads, newest first, stored as JSON in the data folder.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use super::settings::write_atomic;

/// Oldest entries are dropped beyond this.
pub const MAX_ENTRIES: usize = 1000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub title: String,
    pub url: String,
    pub file: Option<PathBuf>,
    /// "Best", "720p", "MP3", …
    pub format: String,
    /// Unix seconds.
    pub finished_at: u64,
}

#[derive(Debug, Default)]
pub struct History {
    pub entries: Vec<Entry>,
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl History {
    pub fn path(data_dir: &Path) -> PathBuf {
        data_dir.join("history.json")
    }

    pub fn load(data_dir: &Path) -> Self {
        let entries = fs::read(Self::path(data_dir))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { entries }
    }

    pub fn save(&self, data_dir: &Path) -> io::Result<()> {
        let json = serde_json::to_vec_pretty(&self.entries).map_err(io::Error::other)?;
        write_atomic(&Self::path(data_dir), &json)
    }

    pub fn add(&mut self, entry: Entry) {
        self.entries.insert(0, entry);
        self.entries.truncate(MAX_ENTRIES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_newest_first_caps_and_round_trips() {
        let dir =
            std::env::temp_dir().join(format!("baixavideo-test-history-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert!(History::load(&dir).entries.is_empty());

        let mut h = History::default();
        for i in 0..MAX_ENTRIES + 5 {
            h.add(Entry {
                title: format!("video {i}"),
                url: format!("https://example.com/{i}"),
                file: Some(PathBuf::from(format!("/out/{i}.mp4"))),
                format: "Best".into(),
                finished_at: i as u64,
            });
        }
        assert_eq!(h.entries.len(), MAX_ENTRIES);
        assert_eq!(h.entries[0].title, format!("video {}", MAX_ENTRIES + 4));

        h.save(&dir).unwrap();
        assert_eq!(History::load(&dir).entries, h.entries);
        let _ = fs::remove_dir_all(&dir);
    }
}
