//! Human-friendly formatting of sizes, speeds, durations and paths.

use std::path::Path;

pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = n as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{n} B")
    } else if value < 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.0} {}", UNITS[unit])
    }
}

pub fn speed(bytes_per_sec: f64) -> String {
    format!("{}/s", bytes(bytes_per_sec as u64))
}

/// `0:07`, `3:45`, `1:02:03`.
pub fn duration(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Replaces the home folder with `~` for display.
pub fn path(p: &Path) -> String {
    if let Some(home) = directories::UserDirs::new().map(|d| d.home_dir().to_path_buf()) {
        if let Ok(rest) = p.strip_prefix(&home) {
            return if rest.as_os_str().is_empty() {
                "~".into()
            } else {
                format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display())
            };
        }
    }
    p.display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(999), "999 B");
        assert_eq!(bytes(1_500), "1.5 KB");
        assert_eq!(bytes(45_600_000), "46 MB");
        assert_eq!(bytes(2_340_000_000), "2.3 GB");
    }

    #[test]
    fn formats_durations() {
        assert_eq!(duration(7.0), "0:07");
        assert_eq!(duration(225.4), "3:45");
        assert_eq!(duration(3723.0), "1:02:03");
        assert_eq!(duration(-3.0), "0:00");
    }

    #[test]
    fn formats_speed() {
        assert_eq!(speed(2_100_000.0), "2.1 MB/s");
    }
}
