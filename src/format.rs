//! Human-friendly formatting helpers (sizes, percentages, relative times).

use chrono::{DateTime, Utc};

/// Formats bytes using binary units with the short labels Docker Desktop uses
/// (e.g. "365.8MB", "1.41GB").
pub fn bytes(n: u64) -> String {
    const K: f64 = 1024.0;
    let n = n as f64;
    if n < K {
        format!("{}B", n as u64)
    } else if n < K * K {
        format!("{:.1}KB", n / K)
    } else if n < K * K * K {
        format!("{:.1}MB", n / (K * K))
    } else {
        format!("{:.2}GB", n / (K * K * K))
    }
}

/// Decimal units with a space, used for disk sizes ("34.36 GB").
pub fn size(n: i64) -> String {
    let n = n.max(0) as f64;
    const K: f64 = 1000.0;
    if n < K {
        format!("{} B", n as u64)
    } else if n < K * K {
        format!("{:.2} kB", n / K)
    } else if n < K * K * K {
        format!("{:.2} MB", n / (K * K))
    } else {
        format!("{:.2} GB", n / (K * K * K))
    }
}

pub fn rate(bytes_per_sec: f64) -> String {
    format!("{}/s", bytes(bytes_per_sec.max(0.0) as u64))
}

pub fn now_unix() -> i64 {
    Utc::now().timestamp()
}

pub fn parse_rfc3339(s: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(s).ok().map(|d| d.timestamp())
}

/// "5 days ago", "2 minutes ago", "just now".
pub fn ago(unix: i64) -> String {
    if unix <= 0 {
        return "-".into();
    }
    let d = (now_unix() - unix).max(0);
    let (n, unit) = if d < 45 {
        return "just now".into();
    } else if d < 3600 {
        ((d + 30) / 60, "minute")
    } else if d < 86400 {
        ((d + 1800) / 3600, "hour")
    } else if d < 86400 * 30 {
        ((d + 43200) / 86400, "day")
    } else if d < 86400 * 365 {
        ((d + 86400 * 15) / (86400 * 30), "month")
    } else {
        (d / (86400 * 365), "year")
    };
    let n = n.max(1);
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

pub fn ago_rfc3339(s: &str) -> String {
    parse_rfc3339(s).map(ago).unwrap_or_else(|| "-".into())
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
