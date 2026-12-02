//! Building yt-dlp command lines. Pure functions, unit tested.

use std::{ffi::OsString, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::engine::binaries::Binaries;

/// Prefixes that mark the lines we ask yt-dlp to print, so they can't be
/// confused with anything else on its output.
pub const PROGRESS_TAG: &str = "[baixavideo:progress]";
pub const POSTPROCESS_TAG: &str = "[baixavideo:postprocess]";
pub const FILE_TAG: &str = "[baixavideo:file]";

pub const DEFAULT_TEMPLATE: &str = "%(title)s [%(id)s].%(ext)s";
/// "Artist - Song.mp3". `artist`/`track` come from the site (YouTube Music)
/// or from the title (see [`MUSIC_TITLE_PATTERN`]).
pub const DEFAULT_MUSIC_TEMPLATE: &str = "%(artist,uploader)s - %(track,title)s.%(ext)s";

/// "Artist - Song" in a video title → `artist` and `track`.
const MUSIC_TITLE_PATTERN: &str = "title:(?P<artist>.+?) - (?P<track>.+)";
/// "(Official Video)", "[Lyrics]", "(Official Audio)", "(Clipe Oficial)", "(4K)"…
const MUSIC_TITLE_NOISE: &str = r"(?i)\s*[(\[][^)\]]*\b(?:official|oficial|lyrics?|letra|audio|áudio|video|vídeo|clipe|visuali[sz]er|hd|4k|mv)\b[^)\]]*[)\]]";
/// Crops the cover to a centered square, as music players expect.
const SQUARE_COVER: &str = "ThumbnailsConvertor+ffmpeg_o:-c:v mjpeg -qmin 1 -qscale:v 1 -vf crop=\"'if(gt(ih,iw),iw,ih)':'if(gt(iw,ih),ih,iw)'\"";

/// Format sort for the MP4 container: H.264 video and AAC audio first.
pub const MP4_COMPATIBLE_SORT: &str = "vcodec:h264,res,acodec:aac";
/// The highest resolution YouTube serves as H.264.
pub const MP4_COMPATIBLE_MAX_HEIGHT: u32 = 1080;

/// File format for audio-only downloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioFormat {
    #[default]
    Mp3,
    M4a,
    Opus,
    Flac,
    Wav,
}

impl AudioFormat {
    pub const ALL: [AudioFormat; 5] = [Self::Mp3, Self::M4a, Self::Opus, Self::Flac, Self::Wav];

    /// yt-dlp's `--audio-format` value, also the file extension.
    pub fn ext(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Opus => "opus",
            Self::Flac => "flac",
            Self::Wav => "wav",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mp3 => "MP3",
            Self::M4a => "M4A",
            Self::Opus => "Opus",
            Self::Flac => "FLAC",
            Self::Wav => "WAV",
        }
    }

    /// yt-dlp can't embed cover art into WAV.
    pub fn supports_cover(self) -> bool {
        self != Self::Wav
    }
}

/// MP3 bitrates offered; 0 means best variable bitrate (`--audio-quality 0`).
pub const MP3_BITRATES: [u32; 5] = [0, 320, 256, 192, 128];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum FormatPreset {
    /// Best video + best audio, merged.
    #[default]
    Best,
    /// Best video no taller than this, + best audio.
    MaxHeight(u32),
    /// Audio only ("Music").
    Audio(AudioFormat),
    /// A raw yt-dlp format selector (`-f`).
    Custom(String),
}

impl FormatPreset {
    pub fn is_audio_only(&self) -> bool {
        matches!(self, Self::Audio(_))
    }

    /// Short label for lists and history ("Best", "720p", "MP3", …).
    /// Short English label, also stored in the history; the UI translates it
    /// with `ui::fmt::preset_label`.
    pub fn label(&self) -> String {
        match self {
            Self::Best => "Best".into(),
            Self::MaxHeight(h) => format!("{h}p"),
            Self::Audio(format) => format.label().into(),
            Self::Custom(f) => format!("format {f}"),
        }
    }

    fn args(&self) -> Vec<String> {
        let s = |v: &[&str]| v.iter().map(|a| a.to_string()).collect();
        match self {
            Self::Best => s(&["-f", "bv*+ba/b"]),
            Self::MaxHeight(h) => vec!["-f".into(), format!("bv*[height<={h}]+ba/b[height<={h}]")],
            // M4A and Opus: YouTube serves them as-is, so no re-encoding.
            Self::Audio(AudioFormat::M4a) => {
                s(&["-f", "ba[ext=m4a]/ba/b", "-x", "--audio-format", "m4a"])
            }
            Self::Audio(format) => s(&["-f", "ba/b", "-x", "--audio-format", format.ext()]),
            Self::Custom(selector) => vec!["-f".into(), selector.clone()],
        }
    }
}

/// File format for videos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Container {
    /// Whatever the best streams come in (often `.webm` on YouTube).
    #[default]
    Auto,
    /// Prefer MP4-compatible streams and always produce `.mp4`.
    Mp4,
    Mkv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Subtitles {
    #[default]
    Off,
    /// Inside the video file.
    Embed,
    /// As separate files next to the video.
    Files,
}

/// Options that apply to every request (lookups and downloads).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Common {
    /// e.g. `"firefox"`: reuse that browser's logins.
    pub cookies_from_browser: Option<String>,
    /// e.g. `"socks5://127.0.0.1:1080"`.
    pub proxy: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DownloadOptions {
    pub url: String,
    pub output_dir: PathBuf,
    pub preset: FormatPreset,
    pub filename_template: String,
    pub container: Container,
    pub subtitles: Subtitles,
    /// yt-dlp language patterns, e.g. `"en.*,pt.*"` or `"all"`.
    pub subtitle_langs: String,
    pub embed_metadata: bool,
    pub embed_thumbnail: bool,
    /// MP3 only; see [`MP3_BITRATES`].
    pub mp3_bitrate: u32,
    /// Audio downloads: artist/title from the video title, cleaned-up titles,
    /// and `music_template` for the file name.
    pub music_tags: bool,
    pub music_template: String,
    pub common: Common,
}

impl Default for DownloadOptions {
    fn default() -> Self {
        Self {
            url: String::new(),
            output_dir: PathBuf::from("."),
            preset: FormatPreset::Best,
            filename_template: DEFAULT_TEMPLATE.into(),
            container: Container::Auto,
            subtitles: Subtitles::Off,
            subtitle_langs: "en.*".into(),
            embed_metadata: false,
            embed_thumbnail: false,
            mp3_bitrate: 0,
            music_tags: false,
            music_template: DEFAULT_MUSIC_TEMPLATE.into(),
            common: Common::default(),
        }
    }
}

/// Arguments used for every call.
pub fn base(bins: &Binaries, common: &Common) -> Vec<OsString> {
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
    if let Some(browser) = common
        .cookies_from_browser
        .as_deref()
        .filter(|b| !b.is_empty())
    {
        args.extend(os(&["--cookies-from-browser", browser]));
    }
    if let Some(proxy) = common.proxy.as_deref().filter(|p| !p.trim().is_empty()) {
        args.extend(os(&["--proxy", proxy.trim()]));
    }
    args
}

pub fn version(bins: &Binaries) -> Vec<OsString> {
    let mut args = base(bins, &Common::default());
    args.push("--version".into());
    args
}

/// Metadata as one JSON document. Playlists are listed flat (entries are not
/// resolved one by one, which would be slow for long playlists).
pub fn info(bins: &Binaries, url: &str, common: &Common) -> Vec<OsString> {
    let mut args = base(bins, common);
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
    let mut args = base(bins, &opts.common);
    let audio = match opts.preset {
        FormatPreset::Audio(format) => Some(format),
        _ => None,
    };
    let music = audio.is_some() && opts.music_tags;
    let template = if music {
        &opts.music_template
    } else {
        &opts.filename_template
    };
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
        template,
    ]));
    args.push("-P".into());
    args.push(opts.output_dir.clone().into());
    args.extend(opts.preset.args().into_iter().map(OsString::from));

    if audio == Some(AudioFormat::Mp3) {
        let quality = match opts.mp3_bitrate {
            0 => "0".to_string(),
            kbps => format!("{kbps}K"),
        };
        args.extend(os(&["--audio-quality", &quality]));
    }
    if music {
        args.extend(os(&[
            "--parse-metadata",
            MUSIC_TITLE_PATTERN,
            "--replace-in-metadata",
            "title,track",
            MUSIC_TITLE_NOISE,
            "",
        ]));
    }

    let video = audio.is_none();
    if video {
        args.extend(os(match opts.container {
            Container::Auto => &[],
            // "Plays everywhere" (QuickTime, phones, TVs): H.264 + AAC first,
            // then resolution. On YouTube that means up to 1080p: higher
            // resolutions only come as AV1/VP9, which QuickTime can't open.
            Container::Mp4 => &[
                "-S",
                MP4_COMPATIBLE_SORT,
                "--merge-output-format",
                "mp4",
                "--remux-video",
                "mp4",
            ],
            Container::Mkv => &["--merge-output-format", "mkv", "--remux-video", "mkv"],
        }));
        match opts.subtitles {
            Subtitles::Off => {}
            Subtitles::Embed => args.extend(os(&[
                "--write-subs",
                "--sub-langs",
                &opts.subtitle_langs,
                "--embed-subs",
            ])),
            Subtitles::Files => {
                args.extend(os(&["--write-subs", "--sub-langs", &opts.subtitle_langs]))
            }
        }
    }
    if opts.embed_metadata {
        args.push("--embed-metadata".into());
    }
    match audio {
        Some(format) if opts.embed_thumbnail && format.supports_cover() => {
            args.extend(os(&[
                "--embed-thumbnail",
                "--convert-thumbnails",
                "jpg",
                "--ppa",
                SQUARE_COVER,
            ]));
        }
        Some(_) => {}
        // Cover art can't go into .webm, which "Auto" may produce.
        None if opts.embed_thumbnail && opts.container != Container::Auto => {
            args.push("--embed-thumbnail".into());
        }
        None => {}
    }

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
            yt_dlp_override: None,
        }
    }

    fn strings(args: Vec<OsString>) -> Vec<String> {
        args.into_iter().map(|a| a.into_string().unwrap()).collect()
    }

    fn opts(preset: FormatPreset) -> DownloadOptions {
        DownloadOptions {
            url: "https://example.com/v".into(),
            output_dir: "/out".into(),
            preset,
            ..Default::default()
        }
    }

    #[test]
    fn base_pins_quickjs_and_ffmpeg() {
        let joined = strings(base(&bins(), &Common::default())).join(" ");
        assert!(joined.contains("--ignore-config"));
        assert!(joined.contains("--no-js-runtimes --js-runtimes quickjs:/c/qjs"));
        assert!(joined.contains("--ffmpeg-location /c"));
        assert!(!joined.contains("--cookies-from-browser") && !joined.contains("--proxy"));
    }

    #[test]
    fn base_without_bundled_tools_uses_yt_dlp_defaults() {
        let b = Binaries {
            ffmpeg_dir: None,
            qjs: None,
            ..bins()
        };
        let args = strings(base(&b, &Common::default()));
        assert!(!args
            .iter()
            .any(|a| a.contains("js-runtimes") || a.contains("ffmpeg")));
    }

    #[test]
    fn common_options_reach_every_call() {
        let common = Common {
            cookies_from_browser: Some("firefox".into()),
            proxy: Some(" socks5://127.0.0.1:1080 ".into()),
        };
        let info = strings(info(&bins(), "https://x", &common)).join(" ");
        assert!(info.contains("--cookies-from-browser firefox"));
        assert!(info.contains("--proxy socks5://127.0.0.1:1080"));

        let mut o = opts(FormatPreset::Best);
        o.common = common;
        assert!(strings(download(&bins(), &o))
            .join(" ")
            .contains("--cookies-from-browser firefox"));
    }

    #[test]
    fn url_always_comes_after_double_dash() {
        let args = strings(info(&bins(), "-oops", &Common::default()));
        assert_eq!(&args[args.len() - 2..], ["--", "-oops"]);

        let mut o = opts(FormatPreset::Best);
        o.url = "--exec=rm".into();
        let args = strings(download(&bins(), &o));
        assert_eq!(&args[args.len() - 2..], ["--", "--exec=rm"]);
    }

    #[test]
    fn download_args_include_preset_and_paths() {
        let joined = strings(download(&bins(), &opts(FormatPreset::MaxHeight(720)))).join(" ");
        assert!(joined.contains("-f bv*[height<=720]+ba/b[height<=720]"));
        assert!(joined.contains("-P /out"));
        assert!(joined.contains(&format!("-o {DEFAULT_TEMPLATE}")));
        assert!(joined.contains(&format!("download:{PROGRESS_TAG}%(progress)j")));
        assert!(joined.contains(&format!("after_move:{FILE_TAG}%(filepath)s")));
        // Defaults add nothing extra.
        for flag in [
            "--merge-output-format",
            "--write-subs",
            "--embed-metadata",
            "--embed-thumbnail",
        ] {
            assert!(!joined.contains(flag), "{flag}");
        }
    }

    #[test]
    fn audio_presets_extract_audio() {
        for format in AudioFormat::ALL {
            let args = FormatPreset::Audio(format).args().join(" ");
            assert!(
                args.contains(&format!("-x --audio-format {}", format.ext())),
                "{args}"
            );
        }
        assert!(FormatPreset::Audio(AudioFormat::M4a)
            .args()
            .join(" ")
            .contains("ba[ext=m4a]"));
    }

    #[test]
    fn mp3_bitrate() {
        let mut o = opts(FormatPreset::Audio(AudioFormat::Mp3));
        assert!(strings(download(&bins(), &o))
            .join(" ")
            .contains("--audio-quality 0"));
        o.mp3_bitrate = 192;
        assert!(strings(download(&bins(), &o))
            .join(" ")
            .contains("--audio-quality 192K"));
        o.preset = FormatPreset::Audio(AudioFormat::Flac);
        assert!(!strings(download(&bins(), &o))
            .join(" ")
            .contains("--audio-quality"));
    }

    #[test]
    fn music_mode_tags_names_and_square_cover() {
        let mut o = opts(FormatPreset::Audio(AudioFormat::Mp3));
        o.music_tags = true;
        o.embed_thumbnail = true;
        let args = strings(download(&bins(), &o));
        let joined = args.join(" ");
        assert!(joined.contains(&format!("-o {DEFAULT_MUSIC_TEMPLATE}")));
        assert!(joined.contains(&format!("--parse-metadata {MUSIC_TITLE_PATTERN}")));
        let i = args
            .iter()
            .position(|a| a == "--replace-in-metadata")
            .unwrap();
        assert_eq!(&args[i + 1..i + 4], ["title,track", MUSIC_TITLE_NOISE, ""]);
        assert!(joined.contains(
            "--embed-thumbnail --convert-thumbnails jpg --ppa ThumbnailsConvertor+ffmpeg_o:"
        ));

        // No cover for WAV; video downloads never get music tags.
        o.preset = FormatPreset::Audio(AudioFormat::Wav);
        assert!(!strings(download(&bins(), &o))
            .join(" ")
            .contains("--embed-thumbnail"));
        o.preset = FormatPreset::Best;
        let joined = strings(download(&bins(), &o)).join(" ");
        assert!(
            !joined.contains("--parse-metadata")
                && joined.contains(&format!("-o {DEFAULT_TEMPLATE}"))
        );
    }

    #[test]
    fn container_and_subtitles_apply_to_video_only() {
        let mut o = opts(FormatPreset::Best);
        o.container = Container::Mp4;
        o.subtitles = Subtitles::Embed;
        o.subtitle_langs = "pt.*".into();
        let joined = strings(download(&bins(), &o)).join(" ");
        assert!(joined.contains(&format!(
            "-S {MP4_COMPATIBLE_SORT} --merge-output-format mp4 --remux-video mp4"
        )));
        assert!(joined.contains("--write-subs --sub-langs pt.* --embed-subs"));

        o.preset = FormatPreset::Audio(AudioFormat::Mp3);
        let joined = strings(download(&bins(), &o)).join(" ");
        assert!(!joined.contains("--merge-output-format") && !joined.contains("--write-subs"));
    }

    #[test]
    fn thumbnail_is_not_embedded_into_webm() {
        let mut o = opts(FormatPreset::Best);
        o.embed_thumbnail = true;
        o.embed_metadata = true;
        let joined = strings(download(&bins(), &o)).join(" ");
        assert!(joined.contains("--embed-metadata"));
        assert!(
            !joined.contains("--embed-thumbnail"),
            "Auto may produce .webm"
        );

        o.container = Container::Mkv;
        assert!(strings(download(&bins(), &o))
            .join(" ")
            .contains("--embed-thumbnail"));

        let mut audio = opts(FormatPreset::Audio(AudioFormat::Mp3));
        audio.embed_thumbnail = true;
        assert!(strings(download(&bins(), &audio))
            .join(" ")
            .contains("--embed-thumbnail"));
    }
}
