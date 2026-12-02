//! Turning yt-dlp's error output into messages people can act on.

use std::fmt;

use crate::tr;

#[derive(Debug, Clone, PartialEq)]
pub enum YtDlpError {
    UnsupportedUrl,
    Private,
    LoginRequired,
    GeoBlocked,
    Unavailable,
    NotFound,
    Network,
    /// yt-dlp's own message, untranslated.
    Other(String),
    Spawn(String),
    BadOutput(String),
}

impl std::error::Error for YtDlpError {}

impl fmt::Display for YtDlpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::UnsupportedUrl => {
                tr!("This link isn't supported.", "Este link não é suportado.").to_string()
            }
            Self::Private => tr!("This video is private.", "Este vídeo é privado.").to_string(),
            Self::LoginRequired => tr!(
                "This site asks you to sign in. Try using your browser's cookies in Settings.",
                "Este site pede login. Tente usar os cookies do seu navegador em Configurações."
            )
            .to_string(),
            Self::GeoBlocked => tr!(
                "This video isn't available in your country.",
                "Este vídeo não está disponível no seu país."
            )
            .to_string(),
            Self::Unavailable => tr!(
                "This video is unavailable.",
                "Este vídeo não está disponível."
            )
            .to_string(),
            Self::NotFound => tr!(
                "Nothing was found at this link (page not found).",
                "Nada foi encontrado neste link (página não encontrada)."
            )
            .to_string(),
            Self::Network => tr!(
                "Network error. Check your internet connection.",
                "Erro de rede. Verifique sua conexão com a internet."
            )
            .to_string(),
            Self::Other(message) => message.clone(),
            Self::Spawn(e) => tr!(
                format!("Could not start yt-dlp: {e}"),
                format!("Não foi possível iniciar o yt-dlp: {e}")
            ),
            Self::BadOutput(e) => tr!(
                format!("Could not read yt-dlp's output: {e}"),
                format!("Não foi possível ler a saída do yt-dlp: {e}")
            ),
        };
        f.write_str(&text)
    }
}

/// Classifies yt-dlp's stderr, using its last `ERROR:` line.
pub fn classify(stderr: &str) -> YtDlpError {
    let message = stderr
        .lines()
        .rev()
        .find_map(|l| l.trim().strip_prefix("ERROR:"))
        .or_else(|| stderr.lines().rev().find(|l| !l.trim().is_empty()))
        .unwrap_or(tr!(
            "yt-dlp failed without an error message",
            "o yt-dlp falhou sem mensagem de erro"
        ))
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
