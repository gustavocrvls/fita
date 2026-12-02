//! Human-friendly formatting of sizes, speeds, durations and paths.

use std::path::Path;

use baixavideo::tr;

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

/// "just now", "5 min ago", "3 h ago", "yesterday", "4 days ago", then a date.
pub fn ago(now: u64, then: u64) -> String {
    let secs = now.saturating_sub(then);
    match secs {
        0..60 => tr!("just now", "agora mesmo").into(),
        60..3600 => tr!(
            format!("{} min ago", secs / 60),
            format!("há {} min", secs / 60)
        ),
        3600..86_400 => tr!(
            format!("{} h ago", secs / 3600),
            format!("há {} h", secs / 3600)
        ),
        86_400..172_800 => tr!("yesterday", "ontem").into(),
        172_800..604_800 => tr!(
            format!("{} days ago", secs / 86_400),
            format!("há {} dias", secs / 86_400)
        ),
        _ => date(then),
    }
}

/// Translates a stored `FormatPreset::label()` ("Best", "720p", "format 137").
pub fn preset_label(label: &str) -> String {
    match label {
        "Best" => tr!("Best", "Melhor").into(),
        _ => match label.strip_prefix("format ") {
            Some(id) => tr!(format!("format {id}"), format!("formato {id}")),
            None => label.into(),
        },
    }
}

/// `YYYY-MM-DD` (UTC) from Unix seconds.
pub fn date(unix: u64) -> String {
    // Howard Hinnant's days-to-civil algorithm.
    let z = (unix / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    tr!(
        format!("{year:04}-{month:02}-{day:02}"),
        format!("{day:02}/{month:02}/{year:04}")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_relative_times_and_dates() {
        let now = 1_764_676_800; // 2025-12-02 12:00 UTC
        assert_eq!(ago(now, now - 5), "just now");
        assert_eq!(ago(now, now - 300), "5 min ago");
        assert_eq!(ago(now, now - 3 * 3600), "3 h ago");
        assert_eq!(ago(now, now - 90_000), "yesterday");
        assert_eq!(ago(now, now - 4 * 86_400), "4 days ago");
        assert_eq!(ago(now, now - 30 * 86_400), "2025-11-02");
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(951_782_400), "2000-02-29");
    }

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
