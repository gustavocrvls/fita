//! Parsing the lines yt-dlp prints during a download. Pure functions, unit tested.

use std::path::PathBuf;

use serde::Deserialize;

use super::args::{FILE_TAG, POSTPROCESS_TAG, PROGRESS_TAG};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Progress {
    pub downloaded_bytes: Option<u64>,
    /// Exact size, or yt-dlp's estimate (see `total_is_estimate`).
    pub total_bytes: Option<u64>,
    pub total_is_estimate: bool,
    /// Bytes per second.
    pub speed: Option<f64>,
    /// Seconds remaining.
    pub eta: Option<u64>,
    /// 0.0..=1.0, from bytes or, failing that, from fragments.
    pub fraction: Option<f32>,
    pub finished: bool,
    /// The file being written (one per format when video and audio are merged).
    pub filename: Option<PathBuf>,
    pub tmpfilename: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OutputLine {
    Download(Progress),
    /// A post-processing step (merging, converting audio, …) started or ended.
    PostProcess {
        name: String,
        finished: bool,
    },
    /// The final file, after all processing.
    FinalFile(PathBuf),
    Other,
}

#[derive(Deserialize)]
struct RawDownload {
    status: Option<String>,
    downloaded_bytes: Option<f64>,
    total_bytes: Option<f64>,
    total_bytes_estimate: Option<f64>,
    speed: Option<f64>,
    eta: Option<f64>,
    fragment_index: Option<f64>,
    fragment_count: Option<f64>,
    filename: Option<String>,
    tmpfilename: Option<String>,
}

#[derive(Deserialize)]
struct RawPostProcess {
    status: Option<String>,
    postprocessor: Option<String>,
}

pub fn parse_line(line: &str) -> OutputLine {
    let line = line.trim_end_matches(['\r', '\n']);
    if let Some(json) = line.strip_prefix(PROGRESS_TAG) {
        serde_json::from_str::<RawDownload>(json)
            .map_or(OutputLine::Other, |raw| OutputLine::Download(raw.into()))
    } else if let Some(json) = line.strip_prefix(POSTPROCESS_TAG) {
        match serde_json::from_str::<RawPostProcess>(json) {
            Ok(raw) => OutputLine::PostProcess {
                name: raw.postprocessor.unwrap_or_default(),
                finished: raw.status.as_deref() == Some("finished"),
            },
            Err(_) => OutputLine::Other,
        }
    } else if let Some(path) = line.strip_prefix(FILE_TAG) {
        OutputLine::FinalFile(PathBuf::from(path))
    } else {
        OutputLine::Other
    }
}

impl From<RawDownload> for Progress {
    fn from(raw: RawDownload) -> Self {
        let bytes = |v: Option<f64>| v.filter(|v| v.is_finite() && *v >= 0.0).map(|v| v as u64);
        let downloaded = bytes(raw.downloaded_bytes);
        let (total, total_is_estimate) =
            match (bytes(raw.total_bytes), bytes(raw.total_bytes_estimate)) {
                (Some(t), _) => (Some(t), false),
                (None, Some(t)) => (Some(t), true),
                (None, None) => (None, false),
            };
        let finished = raw.status.as_deref() == Some("finished");

        let fraction = if finished {
            Some(1.0)
        } else {
            match (downloaded, total, raw.fragment_index, raw.fragment_count) {
                (Some(d), Some(t), _, _) if t > 0 => Some(d as f32 / t as f32),
                (_, _, Some(i), Some(n)) if n > 0.0 => Some((i / n) as f32),
                _ => None,
            }
        }
        .map(|f| f.clamp(0.0, 1.0));

        Progress {
            downloaded_bytes: downloaded,
            total_bytes: total,
            total_is_estimate,
            speed: raw.speed.filter(|s| s.is_finite() && *s >= 0.0),
            eta: bytes(raw.eta),
            fraction,
            finished,
            filename: raw.filename.map(PathBuf::from),
            tmpfilename: raw.tmpfilename.map(PathBuf::from),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_download_progress() {
        let line = format!(
            r#"{PROGRESS_TAG}{{"status": "downloading", "downloaded_bytes": 1024, "total_bytes": 4096, "speed": 512.5, "eta": 6, "filename": "/out/v.f137.mp4", "tmpfilename": "/out/v.f137.mp4.part"}}"#
        );
        let OutputLine::Download(p) = parse_line(&line) else {
            panic!("not a download line")
        };
        assert_eq!(p.downloaded_bytes, Some(1024));
        assert_eq!(p.total_bytes, Some(4096));
        assert!(!p.total_is_estimate);
        assert_eq!(p.fraction, Some(0.25));
        assert_eq!(p.speed, Some(512.5));
        assert_eq!(p.eta, Some(6));
        assert_eq!(p.filename, Some("/out/v.f137.mp4".into()));
        assert!(!p.finished);
    }

    #[test]
    fn uses_estimate_and_fragments_when_needed() {
        let line = format!(
            r#"{PROGRESS_TAG}{{"status": "downloading", "downloaded_bytes": 10, "total_bytes_estimate": 40.0, "speed": null, "eta": null}}"#
        );
        let OutputLine::Download(p) = parse_line(&line) else {
            panic!()
        };
        assert_eq!(p.total_bytes, Some(40));
        assert!(p.total_is_estimate);
        assert_eq!(p.fraction, Some(0.25));
        assert_eq!(p.speed, None);

        let line = format!(
            r#"{PROGRESS_TAG}{{"status": "downloading", "fragment_index": 3, "fragment_count": 12}}"#
        );
        let OutputLine::Download(p) = parse_line(&line) else {
            panic!()
        };
        assert_eq!(p.fraction, Some(0.25));
    }

    #[test]
    fn finished_is_complete() {
        let line = format!(
            r#"{PROGRESS_TAG}{{"status": "finished", "downloaded_bytes": 99, "total_bytes": 100}}"#
        );
        let OutputLine::Download(p) = parse_line(&line) else {
            panic!()
        };
        assert!(p.finished);
        assert_eq!(p.fraction, Some(1.0));
    }

    #[test]
    fn parses_postprocess_and_final_file() {
        let line =
            format!(r#"{POSTPROCESS_TAG}{{"status": "started", "postprocessor": "Merger"}}"#);
        assert_eq!(
            parse_line(&line),
            OutputLine::PostProcess {
                name: "Merger".into(),
                finished: false
            }
        );

        let line = format!("{FILE_TAG}/out/My Video [abc].mp4\r\n");
        assert_eq!(
            parse_line(&line),
            OutputLine::FinalFile("/out/My Video [abc].mp4".into())
        );
    }

    #[test]
    fn ignores_everything_else() {
        assert_eq!(
            parse_line("[youtube] abc: Downloading webpage"),
            OutputLine::Other
        );
        assert_eq!(
            parse_line(&format!("{PROGRESS_TAG}not json")),
            OutputLine::Other
        );
    }
}
