//! Turning yt-dlp's error output into messages people can act on.

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum YtDlpError {
    #[error("This link isn't supported.")]
    UnsupportedUrl,
    #[error("This video is private.")]
    Private,
    #[error("This site asks you to sign in. Try importing cookies from your browser in Settings.")]
    LoginRequired,
    #[error("This video isn't available in your country.")]
    GeoBlocked,
    #[error("This video is unavailable.")]
    Unavailable,
    #[error("Nothing was found at this link (page not found).")]
    NotFound,
    #[error("Network error. Check your internet connection.")]
    Network,
    #[error("{0}")]
    Other(String),
    #[error("Could not start yt-dlp: {0}")]
    Spawn(String),
    #[error("Could not read yt-dlp's output: {0}")]
    BadOutput(String),
}

/// Classifies yt-dlp's stderr, using its last `ERROR:` line.
pub fn classify(stderr: &str) -> YtDlpError {
    let message = stderr
        .lines()
        .rev()
        .find_map(|l| l.trim().strip_prefix("ERROR:"))
        .or_else(|| stderr.lines().rev().find(|l| !l.trim().is_empty()))
        .unwrap_or("yt-dlp failed without an error message")
        .trim();
    let m = message.to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| m.contains(n));

    if has(&["unsupported url"]) {
        YtDlpError::UnsupportedUrl
    } else if has(&["private video", "video is private"]) {
        YtDlpError::Private
    } else if has(&["sign in", "login required", "log in", "--cookies"]) {
        YtDlpError::LoginRequired
    } else if has(&["available in your country", "geo restrict", "geo-restrict"]) {
        YtDlpError::GeoBlocked
    } else if has(&[
        "video unavailable",
        "is unavailable",
        "has been removed",
        "no longer available",
    ]) {
        YtDlpError::Unavailable
    } else if has(&["http error 404", "http error 410"]) {
        // Checked before network errors: "Unable to download webpage: HTTP Error 404".
        YtDlpError::NotFound
    } else if has(&[
        "unable to download webpage",
        "getaddrinfo",
        "nodename nor servname",
        "name or service not known",
        "network is unreachable",
        "timed out",
        "connection refused",
    ]) {
        YtDlpError::Network
    } else {
        YtDlpError::Other(message.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_errors() {
        let cases = [
            ("ERROR: Unsupported URL: https://example.com", YtDlpError::UnsupportedUrl),
            ("ERROR: [youtube] abc: Private video. Sign in if you've been granted access", YtDlpError::Private),
            ("ERROR: [youtube] abc: Sign in to confirm you're not a bot", YtDlpError::LoginRequired),
            ("ERROR: [youtube] abc: The uploader has not made this video available in your country", YtDlpError::GeoBlocked),
            ("ERROR: [youtube] abc: Video unavailable", YtDlpError::Unavailable),
            ("ERROR: [youtube] xxxxxxxxxxx: This video is unavailable", YtDlpError::Unavailable),
            (
                "ERROR: [generic] not-a-video: Unable to download webpage: HTTP Error 404: Not Found (caused by <HTTPError 404: Not Found>)",
                YtDlpError::NotFound,
            ),
            (
                "ERROR: [generic] Unable to download webpage: <urlopen error [Errno 8] nodename nor servname provided>",
                YtDlpError::Network,
            ),
        ];
        for (stderr, expected) in cases {
            assert_eq!(classify(stderr), expected, "{stderr}");
        }
    }

    #[test]
    fn uses_last_error_line_and_keeps_unknown_messages() {
        let stderr = "WARNING: something\nERROR: first\nsome noise\nERROR: Something new broke\n";
        assert_eq!(
            classify(stderr),
            YtDlpError::Other("Something new broke".into())
        );
        assert_eq!(
            classify("Traceback...\nKeyError: 'x'\n"),
            YtDlpError::Other("KeyError: 'x'".into())
        );
    }
}
