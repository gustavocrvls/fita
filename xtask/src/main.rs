//! Build helper tasks. Run with `cargo xtask <task>`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let task = std::env::args().nth(1);
    match task.as_deref() {
        Some("fetch-binaries") => {
            // M1: download yt-dlp, ffmpeg and QuickJS-NG for a target triple
            // into vendor/<triple>/ and verify their SHA-256 sums.
            eprintln!("fetch-binaries: not implemented yet (milestone M1)");
            ExitCode::FAILURE
        }
        _ => {
            eprintln!(
                "Usage: cargo xtask <task>\n\nTasks:\n  fetch-binaries   Download and verify yt-dlp, ffmpeg and qjs (M1)"
            );
            ExitCode::FAILURE
        }
    }
}
