//! Exercise the engine from the command line, without the GUI.
//!
//!   cargo run --example probe -- <url>                         # info only
//!   cargo run --example probe -- <url> --download <dir> [--preset best|720|mp3|m4a]
//!   cargo run --example probe -- <url> --download <dir> --cancel-after 2

use std::{
    path::PathBuf,
    process::ExitCode,
    sync::mpsc,
    time::{Duration, Instant},
};

use baixavideo::engine::{
    binaries, paths,
    ytdlp::{self, AudioFormat, Container, DownloadEvent, DownloadOptions, FormatPreset},
};

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(url) = args.next() else {
        eprintln!("usage: probe <url> [--download <dir>] [--preset best|720|mp3|m4a|opus|flac|wav] [--music] [--mp4] [--cancel-after <secs>]");
        return ExitCode::FAILURE;
    };
    let (mut download_dir, mut preset, mut cancel_after) = (None, FormatPreset::Best, None);
    let mut music = false;
    let mut mp4 = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--download" => download_dir = args.next().map(PathBuf::from),
            "--preset" => {
                preset = match args.next().as_deref() {
                    Some("mp3") => FormatPreset::Audio(AudioFormat::Mp3),
                    Some("m4a") => FormatPreset::Audio(AudioFormat::M4a),
                    Some("opus") => FormatPreset::Audio(AudioFormat::Opus),
                    Some("flac") => FormatPreset::Audio(AudioFormat::Flac),
                    Some("wav") => FormatPreset::Audio(AudioFormat::Wav),
                    Some(h) if h.parse::<u32>().is_ok() => {
                        FormatPreset::MaxHeight(h.parse().unwrap())
                    }
                    _ => FormatPreset::Best,
                }
            }
            // Music mode as the app's defaults: tags, square cover, "Artist - Song" names.
            "--music" => music = true,
            "--mp4" => mp4 = true,
            "--cancel-after" => {
                cancel_after = args
                    .next()
                    .and_then(|s| s.parse().ok())
                    .map(Duration::from_secs)
            }
            other => {
                eprintln!("unknown argument {other}");
                return ExitCode::FAILURE;
            }
        }
    }

    let t = Instant::now();
    let bins = match binaries::prepare(&paths::cache_dir()) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("binaries: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "binaries ready in {:.2?} (bundled: {})",
        t.elapsed(),
        bins.is_bundled()
    );
    println!("  yt-dlp: {}", bins.yt_dlp.display());
    println!("  ffmpeg: {:?}", bins.ffmpeg_dir);
    println!("  qjs:    {:?}", bins.qjs);

    let t = Instant::now();
    match ytdlp::version(&bins) {
        Ok(v) => println!("yt-dlp --version: {v} ({:.2?})", t.elapsed()),
        Err(e) => println!("yt-dlp --version failed: {e}"),
    }

    let t = Instant::now();
    let info = match ytdlp::fetch_info(&bins, &url, &Default::default()) {
        Ok(info) => info,
        Err(e) => {
            eprintln!("info failed after {:.2?}: {e}", t.elapsed());
            return ExitCode::FAILURE;
        }
    };
    println!("info in {:.2?}:", t.elapsed());
    println!("  title:    {:?}", info.title);
    println!(
        "  uploader: {:?}",
        info.uploader.as_ref().or(info.channel.as_ref())
    );
    println!("  duration: {:?}s", info.duration);
    if info.is_playlist() {
        println!("  playlist: {} entries", info.entries().count());
        for e in info.entries().take(5) {
            println!("    - {:?} {:?}", e.title, e.url);
        }
    } else {
        println!(
            "  formats:  {} (heights {:?})",
            info.formats.len(),
            info.heights()
        );
    }

    let Some(output_dir) = download_dir else {
        return ExitCode::SUCCESS;
    };
    let opts = DownloadOptions {
        url,
        container: if mp4 { Container::Mp4 } else { Container::Auto },
        output_dir,
        preset,
        music_tags: music,
        embed_metadata: music,
        embed_thumbnail: music,
        ..Default::default()
    };
    let (tx, rx) = mpsc::channel();
    let t = Instant::now();
    let handle = match ytdlp::start_download(&bins, &opts, move |ev| {
        let _ = tx.send(ev);
    }) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("download failed to start: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut cancel_sent = false;
    loop {
        if let Some(after) = cancel_after {
            if !cancel_sent && t.elapsed() >= after {
                println!("\n-> cancelling");
                handle.cancel();
                cancel_sent = true;
            }
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(DownloadEvent::Progress(p)) => println!(
                "  {:>5.1}%  {:>10} / {:>10}{}  {:>10}/s  eta {:>4}s  {}",
                p.fraction.unwrap_or(0.0) * 100.0,
                p.downloaded_bytes.unwrap_or(0),
                p.total_bytes.map_or("?".into(), |t| t.to_string()),
                if p.total_is_estimate { "~" } else { " " },
                p.speed.map_or("?".into(), |s| format!("{s:.0}")),
                p.eta.map_or("?".into(), |e| e.to_string()),
                p.filename
                    .as_deref()
                    .and_then(|f| f.file_name())
                    .map_or(String::new(), |f| f.to_string_lossy().into_owned()),
            ),
            Ok(DownloadEvent::PostProcessing(step)) => println!("  post-processing: {step}"),
            Ok(DownloadEvent::Finished { file }) => {
                println!("finished in {:.2?}: {file:?}", t.elapsed());
                return ExitCode::SUCCESS;
            }
            Ok(DownloadEvent::Failed(e)) => {
                println!("failed after {:.2?}: {e}", t.elapsed());
                return ExitCode::FAILURE;
            }
            Ok(DownloadEvent::Cancelled) => {
                println!("cancelled after {:.2?}", t.elapsed());
                return ExitCode::SUCCESS;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                println!("worker ended without a final event");
                return ExitCode::FAILURE;
            }
        }
    }
}
