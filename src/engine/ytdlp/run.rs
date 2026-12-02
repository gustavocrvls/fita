//! Running yt-dlp: metadata requests and downloads with live progress.

use std::{
    collections::VecDeque,
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Output, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread::{self, JoinHandle},
};

use super::{
    args::{self, Common, DownloadOptions},
    error::{classify, YtDlpError},
    info::MediaInfo,
    progress::{parse_line, OutputLine, Progress},
};
use crate::engine::{
    binaries::Binaries,
    process::{command, kill_tree},
};

/// yt-dlp's version string, e.g. `2026.11.23`.
pub fn version(bins: &Binaries) -> Result<String, YtDlpError> {
    let out = run_to_end(bins, args::version(bins))?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Title, formats, playlist entries… for `url`. Blocks until yt-dlp is done.
pub fn fetch_info(bins: &Binaries, url: &str, common: &Common) -> Result<MediaInfo, YtDlpError> {
    let out = run_to_end(bins, args::info(bins, url, common))?;
    serde_json::from_slice(&out.stdout).map_err(|e| YtDlpError::BadOutput(e.to_string()))
}

fn run_to_end(bins: &Binaries, args: Vec<std::ffi::OsString>) -> Result<Output, YtDlpError> {
    let out = command(&bins.yt_dlp)
        .args(args)
        .output()
        .map_err(|e| YtDlpError::Spawn(e.to_string()))?;
    if out.status.success() {
        Ok(out)
    } else {
        Err(classify(&String::from_utf8_lossy(&out.stderr)))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DownloadEvent {
    Progress(Progress),
    /// A post-processing step started, e.g. `"Merger"` or `"ExtractAudio"`.
    PostProcessing(String),
    /// Done. `file` is the final path, when yt-dlp reported it.
    Finished {
        file: Option<PathBuf>,
    },
    Failed(YtDlpError),
    /// Stopped by [`DownloadHandle::cancel`]; partial files were removed.
    Cancelled,
}

/// A running download. Dropping it does not stop the download.
pub struct DownloadHandle {
    shared: Arc<Shared>,
    thread: JoinHandle<()>,
}

struct Shared {
    /// Set while the process may still be running.
    pid: Mutex<Option<u32>>,
    cancelled: AtomicBool,
}

impl DownloadHandle {
    /// Stops the download (yt-dlp and any ffmpeg it started). The final event
    /// is then [`DownloadEvent::Cancelled`], unless it had already finished.
    pub fn cancel(&self) {
        self.shared.cancelled.store(true, Ordering::SeqCst);
        if let Some(pid) = *self.shared.pid.lock().unwrap() {
            kill_tree(pid);
        }
    }

    pub fn is_finished(&self) -> bool {
        self.thread.is_finished()
    }
}

/// Starts a download in the background. `on_event` is called from a worker
/// thread; the last call is always `Finished`, `Failed` or `Cancelled`.
pub fn start_download(
    bins: &Binaries,
    opts: &DownloadOptions,
    mut on_event: impl FnMut(DownloadEvent) + Send + 'static,
) -> Result<DownloadHandle, YtDlpError> {
    let spawn_err = |e: std::io::Error| YtDlpError::Spawn(e.to_string());

    let mut child = command(&bins.yt_dlp)
        .args(args::download(bins, opts))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(spawn_err)?;
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");

    let shared = Arc::new(Shared {
        pid: Mutex::new(Some(child.id())),
        cancelled: AtomicBool::new(false),
    });

    // In quiet mode (implied by `--print`) yt-dlp writes download progress to
    // stdout but post-processing progress to stderr, so both streams are read
    // into one channel and every line is parsed, whichever stream it came from.
    let (lines_tx, lines) = mpsc::channel::<(Stream, String)>();
    let readers = [
        (Stream::Stdout, Box::new(stdout) as Box<dyn Read + Send>),
        (Stream::Stderr, Box::new(stderr)),
    ]
    .map(|(stream, reader)| {
        let tx = lines_tx.clone();
        thread::spawn(move || {
            for_each_line(reader, |line| drop(tx.send((stream, line.to_string()))))
        })
    });
    drop(lines_tx);

    let worker_shared = Arc::clone(&shared);
    let thread = thread::Builder::new()
        .name("yt-dlp download".into())
        .spawn(move || {
            let mut final_file = None;
            let mut written: Vec<PathBuf> = Vec::new();
            let mut stderr_tail = VecDeque::with_capacity(50);

            // Ends when both streams are closed.
            for (stream, line) in lines {
                match parse_line(&line) {
                    OutputLine::Download(p) => {
                        for path in [&p.filename, &p.tmpfilename].into_iter().flatten() {
                            if !written.contains(path) {
                                written.push(path.clone());
                            }
                        }
                        on_event(DownloadEvent::Progress(p));
                    }
                    OutputLine::PostProcess {
                        name,
                        finished: false,
                    } => {
                        on_event(DownloadEvent::PostProcessing(name));
                    }
                    OutputLine::FinalFile(path) => final_file = Some(path),
                    OutputLine::PostProcess { .. } => {}
                    OutputLine::Other if stream == Stream::Stderr => {
                        if stderr_tail.len() == 50 {
                            stderr_tail.pop_front();
                        }
                        stderr_tail.push_back(line);
                    }
                    OutputLine::Other => {}
                }
            }
            for reader in readers {
                let _ = reader.join();
            }

            let status = child.wait();
            *worker_shared.pid.lock().unwrap() = None;
            let stderr = Vec::from(stderr_tail).join("\n");
            let succeeded = status.as_ref().is_ok_and(|s| s.success());

            let event = if succeeded {
                DownloadEvent::Finished { file: final_file }
            } else if worker_shared.cancelled.load(Ordering::SeqCst) {
                remove_partial_files(&written);
                DownloadEvent::Cancelled
            } else {
                match status {
                    Ok(_) => DownloadEvent::Failed(classify(&stderr)),
                    Err(e) => DownloadEvent::Failed(YtDlpError::Spawn(e.to_string())),
                }
            };
            on_event(event);
        })
        .map_err(spawn_err)?;

    Ok(DownloadHandle { shared, thread })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stream {
    Stdout,
    Stderr,
}

/// Calls `f` for each line, tolerating invalid UTF-8.
fn for_each_line(reader: impl Read, mut f: impl FnMut(&str)) {
    let mut reader = BufReader::new(reader);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => f(String::from_utf8_lossy(&buf).trim_end_matches(['\r', '\n'])),
        }
    }
}

/// Removes every file a cancelled download wrote: the per-format files, their
/// `.part` / `.part-FragN` / `.ytdl` leftovers.
fn remove_partial_files(written: &[PathBuf]) {
    for path in written {
        let _ = fs::remove_file(path);
        let (Some(dir), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str()))
        else {
            continue;
        };
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(other) = file_name.to_str() else {
                continue;
            };
            if other.starts_with(name) && (other.contains(".part") || other.ends_with(".ytdl")) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}
