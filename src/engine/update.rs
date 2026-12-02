//! yt-dlp updates: from the Settings button, or automatically at most once a
//! day when "update automatically" is on (`check_due` / `record_check`).
//!
//! The newest official release is downloaded, checked against the SHA-256 sums
//! published with it, and unpacked into `<data>/yt-dlp/<version>/`. The bundled
//! copy is never touched; "reset" just deletes the updated one. An updated copy
//! is only used while it is newer than the bundled one, so a later app release
//! with a newer bundled yt-dlp wins automatically.

use std::{
    fs,
    io::{self, Cursor, Read},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

use crate::tr;

use super::{binaries::Binaries, hex};

const RELEASES: &str = "https://github.com/yt-dlp/yt-dlp/releases";
const LATEST_API: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";

/// The folder build ("onedir" zip) for this platform; see `xtask/src/manifest.rs`.
pub fn asset_name() -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        Some("yt-dlp_macos.zip")
    } else if cfg!(all(windows, target_arch = "x86_64")) {
        Some("yt-dlp_win.zip")
    } else if cfg!(all(windows, target_arch = "aarch64")) {
        Some("yt-dlp_win_arm64.zip")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("yt-dlp_linux.zip")
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some("yt-dlp_linux_aarch64.zip")
    } else {
        None
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    AlreadyLatest(String),
    Installed(String),
}

#[derive(Debug, Clone)]
pub enum UpdateError {
    Unsupported,
    Network(String),
    Checksum,
    /// Already translated.
    Other(String),
}

impl std::error::Error for UpdateError {}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            Self::Unsupported => tr!(
                "Updates aren't available for this platform.",
                "Atualizações não estão disponíveis para esta plataforma."
            )
            .to_string(),
            Self::Network(e) => tr!(
                format!("Couldn't reach GitHub: {e}"),
                format!("Não foi possível acessar o GitHub: {e}")
            ),
            Self::Checksum => tr!(
                "The download didn't match its published checksum.",
                "O download não confere com o checksum publicado."
            )
            .to_string(),
            Self::Other(message) => message.clone(),
        };
        f.write_str(&text)
    }
}

/// Automatic checks happen at most this often.
pub const CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;

/// Outside `root()`, so "reset" doesn't clear it.
fn check_file(data_dir: &Path) -> PathBuf {
    data_dir.join("yt-dlp-last-check")
}

/// Whether an automatic check is due: never checked, a day has passed, or the
/// clock went backwards.
pub fn check_due(data_dir: &Path, now: u64) -> bool {
    let last = fs::read_to_string(check_file(data_dir))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok());
    match last {
        Some(last) if last <= now => now - last >= CHECK_INTERVAL_SECS,
        _ => true,
    }
}

/// Remembers a successful check (Unix seconds).
pub fn record_check(data_dir: &Path, now: u64) -> io::Result<()> {
    super::settings::write_atomic(&check_file(data_dir), now.to_string().as_bytes())
}

fn root(data_dir: &Path) -> PathBuf {
    data_dir.join("yt-dlp")
}

/// The updated yt-dlp, if one is installed: `(version, executable)`.
pub fn installed(data_dir: &Path) -> Option<(String, PathBuf)> {
    let current = fs::read_to_string(root(data_dir).join("current")).ok()?;
    let mut lines = current.lines();
    let (version, exe) = (lines.next()?.trim(), lines.next()?.trim());
    let path = root(data_dir).join(version).join(exe);
    path.is_file().then(|| (version.to_string(), path))
}

/// Points `bins` at the updated yt-dlp when it is newer than the bundled one.
pub fn apply(bins: &mut Binaries, data_dir: &Path) {
    let Some((version, exe)) = installed(data_dir) else {
        return;
    };
    let newer = bins
        .bundled_version("yt-dlp")
        .is_none_or(|bundled| version.as_str() > bundled);
    if newer {
        bins.yt_dlp = exe;
        bins.yt_dlp_override = Some(version);
    }
}

/// Removes the updated copy, going back to the bundled one.
pub fn reset(data_dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(root(data_dir)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Downloads and installs the latest yt-dlp unless `current` already is it.
pub fn install_latest(data_dir: &Path, current: Option<&str>) -> Result<Outcome, UpdateError> {
    let asset = asset_name().ok_or(UpdateError::Unsupported)?;

    let latest: serde_json::Value =
        serde_json::from_slice(&get(LATEST_API, 1 << 20)?).map_err(|e| {
            UpdateError::Other(tr!(
                format!("Unexpected answer from GitHub: {e}"),
                format!("Resposta inesperada do GitHub: {e}")
            ))
        })?;
    let tag = latest["tag_name"]
        .as_str()
        .filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'))
        .ok_or_else(|| {
            UpdateError::Other(
                tr!(
                    "GitHub didn't say which version is latest.",
                    "O GitHub não informou qual é a versão mais recente."
                )
                .into(),
            )
        })?
        .to_string();
    if current == Some(tag.as_str()) {
        return Ok(Outcome::AlreadyLatest(tag));
    }

    let sums = String::from_utf8_lossy(&get(
        &format!("{RELEASES}/download/{tag}/SHA2-256SUMS"),
        1 << 20,
    )?)
    .into_owned();
    let expected = sums
        .lines()
        .find_map(|line| {
            let (hash, name) = line.split_once(char::is_whitespace)?;
            (name.trim().trim_start_matches('*') == asset).then(|| hash.to_ascii_lowercase())
        })
        .ok_or_else(|| {
            UpdateError::Other(tr!(
                format!("No checksum published for {asset}."),
                format!("Nenhum checksum publicado para {asset}.")
            ))
        })?;

    let bytes = get(&format!("{RELEASES}/download/{tag}/{asset}"), 300 << 20)?;
    if hex(&Sha256::digest(&bytes)) != expected {
        return Err(UpdateError::Checksum);
    }

    install_zip(data_dir, &tag, &bytes).map_err(|e| {
        UpdateError::Other(tr!(
            format!("Couldn't install it: {e}"),
            format!("Não foi possível instalar: {e}")
        ))
    })?;
    Ok(Outcome::Installed(tag))
}

fn install_zip(data_dir: &Path, tag: &str, bytes: &[u8]) -> io::Result<()> {
    let root = root(data_dir);
    let staging = root.join(format!("{tag}.tmp"));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging)?;

    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(io::Error::other)?;
    let exe = root_executable(&mut archive)?;
    archive.extract(&staging).map_err(io::Error::other)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(staging.join(&exe), fs::Permissions::from_mode(0o755))?;
    }

    let target = root.join(tag);
    let _ = fs::remove_dir_all(&target);
    fs::rename(&staging, &target)?;
    super::settings::write_atomic(&root.join("current"), format!("{tag}\n{exe}\n").as_bytes())?;

    // Older updated versions (best effort: may be in use on Windows).
    for entry in fs::read_dir(&root)?.flatten() {
        let name = entry.file_name();
        if name != *tag && name != "current" && entry.path().is_dir() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    Ok(())
}

/// The only file at the zip's root (everything else is in `_internal/`).
fn root_executable<R: io::Read + io::Seek>(archive: &mut zip::ZipArchive<R>) -> io::Result<String> {
    let mut found = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(io::Error::other)?;
        if let Some(path) = entry.enclosed_name() {
            if entry.is_file() && path.components().count() == 1 {
                found.push(path.to_string_lossy().into_owned());
            }
        }
    }
    match <[String; 1]>::try_from(found) {
        Ok([exe]) => Ok(exe),
        Err(other) => Err(io::Error::other(format!(
            "unexpected archive layout: {other:?}"
        ))),
    }
}

fn get(url: &str, limit: u64) -> Result<Vec<u8>, UpdateError> {
    let mut response = ureq::get(url)
        .header("Accept", "application/json, */*")
        .call()
        .map_err(|e| UpdateError::Network(e.to_string()))?;
    let mut bytes = Vec::new();
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .reader()
        .read_to_end(&mut bytes)
        .map_err(|e| UpdateError::Network(e.to_string()))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bins(bundled: &str) -> Binaries {
        Binaries {
            yt_dlp: "/bundled/yt-dlp".into(),
            ffmpeg_dir: None,
            qjs: None,
            versions: vec![("yt-dlp", Box::leak(bundled.to_string().into_boxed_str()))],
            yt_dlp_override: None,
        }
    }

    #[test]
    fn uses_updated_copy_only_while_newer() {
        let dir =
            std::env::temp_dir().join(format!("baixavideo-test-update-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let version_dir = root(&dir).join("2026.12.10");
        fs::create_dir_all(&version_dir).unwrap();
        fs::write(version_dir.join("yt-dlp_macos"), b"").unwrap();
        fs::write(root(&dir).join("current"), "2026.12.10\nyt-dlp_macos\n").unwrap();

        let mut older_bundle = bins("2026.11.23");
        apply(&mut older_bundle, &dir);
        assert_eq!(older_bundle.yt_dlp, version_dir.join("yt-dlp_macos"));
        assert_eq!(older_bundle.yt_dlp_override.as_deref(), Some("2026.12.10"));

        let mut newer_bundle = bins("2027.01.05");
        apply(&mut newer_bundle, &dir);
        assert_eq!(newer_bundle.yt_dlp, PathBuf::from("/bundled/yt-dlp"));
        assert_eq!(newer_bundle.yt_dlp_override, None);

        reset(&dir).unwrap();
        assert!(installed(&dir).is_none());
        reset(&dir).unwrap(); // idempotent
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn checks_at_most_once_a_day() {
        let dir =
            std::env::temp_dir().join(format!("baixavideo-test-check-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let now = 1_800_000_000;
        assert!(check_due(&dir, now), "never checked");
        record_check(&dir, now).unwrap();
        assert!(!check_due(&dir, now + 60));
        assert!(!check_due(&dir, now + CHECK_INTERVAL_SECS - 1));
        assert!(check_due(&dir, now + CHECK_INTERVAL_SECS));
        assert!(check_due(&dir, now - 10), "clock went backwards");
        reset(&dir).unwrap();
        assert!(!check_due(&dir, now + 60), "reset keeps the check time");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Downloads the real latest release: `cargo test -- --ignored update`.
    #[test]
    #[ignore = "network"]
    fn installs_latest_release() {
        let dir =
            std::env::temp_dir().join(format!("baixavideo-test-update-net-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let Outcome::Installed(tag) = install_latest(&dir, Some("0")).unwrap() else {
            panic!("expected an install");
        };
        let (version, exe) = installed(&dir).unwrap();
        assert_eq!(version, tag);
        let out = std::process::Command::new(&exe)
            .arg("--version")
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), tag);
        assert_eq!(
            install_latest(&dir, Some(&tag)).unwrap(),
            Outcome::AlreadyLatest(tag)
        );
        reset(&dir).unwrap();
    }
}
