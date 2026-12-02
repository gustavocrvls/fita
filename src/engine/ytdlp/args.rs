//! Building yt-dlp command lines. Pure functions, unit tested.

use std::{ffi::OsString, path::PathBuf};

use crate::engine::binaries::Binaries;

/// Prefixes that mark the lines we ask yt-dlp to print, so they can't be
/// confused with anything else on stdout.
pub const PROGRESS_TAG: &str = "[baixavideo:progress]";
pub const POSTPROCESS_TAG: &str = "[baixavideo:postprocess]";
pub const FILE_TAG: &str = "[baixavideo:file]";

pub const DEFAULT_TEMPLATE: &str = "%(title)s [%(id)s].%(ext)s";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatPreset {
    /// Best video + best audio, merged.
    Best,
    /// Best video no taller than this, + best audio.
    MaxHeight(u32),
    AudioMp3,
    AudioM4a,
    /// A raw yt-dlp format selector (`-f`).
    Custom(String),
}

impl FormatPreset {
    fn args(&self) -> Vec<String> {
        let s = |v: &[&str]| v.iter().map(|a| a.to_string()).collect();
        match self {
            Self::Best => s(&["-f", "bv*+ba/b"]),
            Self::MaxHeight(h) => vec!["-f".into(), format!("bv*[height<={h}]+ba/b[height<={h}]")],
            Self::AudioMp3 => s(&[
                "-f",
                "ba/b",
                "-x",
                "--audio-format",
                "mp3",
                "--audio-quality",
                "0",
            ]),
            Self::AudioM4a => s(&["-f", "ba[ext=m4a]/ba/b", "-x", "--audio-format", "m4a"]),
            Self::Custom(selector) => vec!["-f".into(), selector.clone()],
        }
    }
}

#[derive(Debug, Clone)]
pub struct DownloadOptions {
    pub url: String,
    pub output_dir: PathBuf,
    pub preset: FormatPreset,
    pub filename_template: String,
}

/// Arguments used for every call.
pub fn base(bins: &Binaries) -> Vec<OsString> {
    let mut args = os(&["--ignore-config", "--encoding", "utf-8", "--color", "never"]);
    if let Some(qjs) = &bins.qjs {
        // Clear the defaults first so a Deno/Node the user happens to have
        // installed doesn't take priority: same behavior on every machine.
        args.extend(os(&["--no-js-runtimes", "--js-runtimes"]));
        let mut runtime = OsString::from("quickjs:");
        runtime.push(qjs);
        args.push(runtime);
    }
    if let Some(dir) = &bins.ffmpeg_dir {
        args.push("--ffmpeg-location".into());
        args.push(dir.into());
    }
    args
}

pub fn version(bins: &Binaries) -> Vec<OsString> {
    let mut args = base(bins);
    args.push("--version".into());
    args
}

/// Metadata as one JSON document. Playlists are listed flat (entries are not
/// resolved one by one, which would be slow for long playlists).
pub fn info(bins: &Binaries, url: &str) -> Vec<OsString> {
    let mut args = base(bins);
    args.extend(os(&[
        "--dump-single-json",
        "--flat-playlist",
        "--no-warnings",
        "--",
        url,
    ]));
    args
}

pub fn download(bins: &Binaries, opts: &DownloadOptions) -> Vec<OsString> {
    let mut args = base(bins);
    args.extend(os(&[
        "--newline",
        // `--print` implies `--quiet`; `--progress` keeps progress output on.
        "--progress",
        "--progress-template",
        &format!("download:{PROGRESS_TAG}%(progress)j"),
        "--progress-template",
        &format!("postprocess:{POSTPROCESS_TAG}%(progress)j"),
        "--print",
        &format!("after_move:{FILE_TAG}%(filepath)s"),
        "--no-simulate",
        // Playlist entries are queued as separate downloads.
        "--no-playlist",
        "-o",
        &opts.filename_template,
    ]));
    args.push("-P".into());
    args.push(opts.output_dir.clone().into());
    args.extend(opts.preset.args().into_iter().map(OsString::from));
    // `--` so a "URL" starting with `-` can never be read as an option.
    args.push("--".into());
    args.push(opts.url.clone().into());
    args
}

fn os(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bins() -> Binaries {
        Binaries {
            yt_dlp: "/c/yt-dlp".into(),
            ffmpeg_dir: Some("/c".into()),
            qjs: Some("/c/qjs".into()),
            versions: vec![],
        }
    }

    fn strings(args: Vec<OsString>) -> Vec<String> {
        args.into_iter().map(|a| a.into_string().unwrap()).collect()
    }

    #[test]
    fn base_pins_quickjs_and_ffmpeg() {
        let args = strings(base(&bins()));
        let joined = args.join(" ");
        assert!(joined.contains("--ignore-config"));
        assert!(joined.contains("--no-js-runtimes --js-runtimes quickjs:/c/qjs"));
        assert!(joined.contains("--ffmpeg-location /c"));
    }

    #[test]
    fn base_without_bundled_tools_uses_yt_dlp_defaults() {
        let b = Binaries {
            ffmpeg_dir: None,
            qjs: None,
            ..bins()
        };
        let args = strings(base(&b));
        assert!(!args
            .iter()
            .any(|a| a.contains("js-runtimes") || a.contains("ffmpeg")));
    }

    #[test]
    fn url_always_comes_after_double_dash() {
        let args = strings(info(&bins(), "-oops"));
        assert_eq!(&args[args.len() - 2..], ["--", "-oops"]);

        let opts = DownloadOptions {
            url: "--exec=rm".into(),
            output_dir: "/out".into(),
            preset: FormatPreset::Best,
            filename_template: DEFAULT_TEMPLATE.into(),
        };
        let args = strings(download(&bins(), &opts));
        assert_eq!(&args[args.len() - 2..], ["--", "--exec=rm"]);
    }

    #[test]
    fn download_args_include_preset_and_paths() {
        let opts = DownloadOptions {
            url: "https://example.com/v".into(),
            output_dir: "/out".into(),
            preset: FormatPreset::MaxHeight(720),
            filename_template: DEFAULT_TEMPLATE.into(),
        };
        let joined = strings(download(&bins(), &opts)).join(" ");
        assert!(joined.contains("-f bv*[height<=720]+ba/b[height<=720]"));
        assert!(joined.contains("-P /out"));
        assert!(joined.contains(&format!("-o {DEFAULT_TEMPLATE}")));
        assert!(joined.contains(&format!("download:{PROGRESS_TAG}%(progress)j")));
        assert!(joined.contains(&format!("after_move:{FILE_TAG}%(filepath)s")));
    }

    #[test]
    fn audio_presets_extract_audio() {
        let mp3 = FormatPreset::AudioMp3.args().join(" ");
        assert!(mp3.contains("-x --audio-format mp3"));
        let m4a = FormatPreset::AudioM4a.args().join(" ");
        assert!(m4a.contains("-x --audio-format m4a"));
    }
}
