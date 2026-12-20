// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Parse build timestamps in the formats seen in `--version` output.

use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Utc};

/// Formats that carry a UTC offset (`%z` accepts `-0800`, `%:z` `-08:00`).
const OFFSET_FORMATS: &[&str] = &[
    "%Y-%m-%dT%H:%M:%S%z",
    "%Y-%m-%dT%H:%M:%S%.f%z",
    "%Y-%m-%d %H:%M:%S %z",
    "%Y-%m-%d %H:%M:%S%z",
    "%Y-%m-%dT%H:%M:%S%:z",
];

/// Formats without an offset; read as UTC when suffixed `Z`/`UTC`, else local.
const NAIVE_FORMATS: &[&str] = &["%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M"];

/// Parse a build timestamp. Accepts RFC 3339, `%Y-%m-%dT%H:%M:%S%z`
/// (what sw-install's own build.rs writes), a few common variants, and
/// Unix epoch seconds. Returns `None` if nothing matches.
#[must_use]
pub fn parse_timestamp(text: &str) -> Option<DateTime<Utc>> {
    let text = text.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(text) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Some(dt) = OFFSET_FORMATS
        .iter()
        .find_map(|f| DateTime::parse_from_str(text, f).ok())
    {
        return Some(dt.with_timezone(&Utc));
    }
    if let Some(dt) = parse_naive(text) {
        return Some(dt);
    }
    text.parse::<i64>()
        .ok()
        .and_then(|s| Utc.timestamp_opt(s, 0).single())
}

fn parse_naive(text: &str) -> Option<DateTime<Utc>> {
    let bare = text.trim_end_matches(" UTC").trim_end_matches('Z');
    let is_utc = bare.len() != text.len();
    let naive = NAIVE_FORMATS
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(bare, f).ok())?;
    if is_utc {
        return Some(naive.and_utc());
    }
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|dt| dt.with_timezone(&Utc))
}
