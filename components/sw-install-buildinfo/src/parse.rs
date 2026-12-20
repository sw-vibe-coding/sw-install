// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Parse `Key: value` lines from `--version` output.

use crate::BuildInfo;
use crate::time::parse_timestamp;

const REPO_KEYS: &[&str] = &["repository", "repo", "source"];
const COMMIT_KEYS: &[&str] = &["commit", "git commit", "git hash", "git sha", "sha", "hash"];
const TIME_KEYS: &[&str] = &[
    "timestamp",
    "build timestamp",
    "build time",
    "build date",
    "built",
];

/// Parse build information from `--version` output.
///
/// Keys are matched case-insensitively; the first match for each field wins.
#[must_use]
pub fn parse_version_output(text: &str) -> BuildInfo {
    let mut info = BuildInfo::default();
    for (key, value) in text.lines().filter_map(split_key_value) {
        apply_field(&mut info, &key, value);
    }
    info
}

fn split_key_value(line: &str) -> Option<(String, &str)> {
    let (key, value) = line.split_once(':')?;
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    Some((key.trim().to_lowercase(), value))
}

fn apply_field(info: &mut BuildInfo, key: &str, value: &str) {
    if info.repository.is_none() && REPO_KEYS.contains(&key) {
        info.repository = Some(value.to_string());
    } else if info.commit.is_none() && COMMIT_KEYS.contains(&key) {
        let sha = value.split_whitespace().next().unwrap_or(value);
        let sha = sha.trim_end_matches("-dirty");
        if sha.len() >= 7 && sha.chars().all(|c| c.is_ascii_hexdigit()) {
            info.commit = Some(sha.to_lowercase());
        }
    } else if info.built_at.is_none() && TIME_KEYS.contains(&key) {
        info.built_at = parse_timestamp(value);
    }
}
