// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Tests for the update rule and the end-to-end check.

use chrono::{DateTime, TimeZone, Utc};
use std::collections::HashMap;
use sw_install_buildinfo::{BuildInfo, RepoId};
use sw_install_check::{
    Checker, CommitInfo, CommitSource, Status, Summary, evaluate, parse_commit_json,
};

const LATEST_SHA: &str = "def5678aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn t(day: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2025, 11, day, 12, 0, 0).unwrap()
}

fn latest() -> CommitInfo {
    CommitInfo {
        sha: LATEST_SHA.into(),
        date: t(15),
    }
}

fn build(commit: Option<&str>, day: Option<u32>) -> BuildInfo {
    BuildInfo {
        repository: Some("https://github.com/softwarewrighter/ask".into()),
        commit: commit.map(String::from),
        built_at: day.map(t),
    }
}

#[test]
fn same_sha_is_up_to_date_even_if_dates_disagree() {
    let status = evaluate(&build(Some("def5678"), Some(1)), &latest());
    assert_eq!(status, Status::UpToDate { sha_match: true });
}

#[test]
fn built_before_latest_commit_needs_update() {
    let status = evaluate(&build(Some("abc1234"), Some(10)), &latest());
    assert_eq!(status, Status::UpdateAvailable);
    assert!(status.needs_attention());
}

#[test]
fn built_after_latest_commit_from_other_sha_is_flagged() {
    let status = evaluate(&build(Some("abc1234"), Some(20)), &latest());
    assert_eq!(status, Status::ShaDiffers);
    assert!(status.needs_attention());
}

#[test]
fn built_after_latest_commit_without_sha_is_up_to_date() {
    let status = evaluate(&build(None, Some(20)), &latest());
    assert_eq!(status, Status::UpToDate { sha_match: false });
    assert!(!status.needs_attention());
}

#[test]
fn sha_without_timestamp_that_differs_is_flagged() {
    assert_eq!(
        evaluate(&build(Some("abc1234"), None), &latest()),
        Status::ShaDiffers
    );
}

#[test]
fn nothing_to_compare_is_unknown() {
    assert!(matches!(
        evaluate(&build(None, None), &latest()),
        Status::Unknown(_)
    ));
}

#[test]
fn parses_github_commit_json() {
    let json = r#"{"sha":"DEF5678","commit":{"committer":{"date":"2025-11-15T12:00:00Z"},
        "author":{"date":"2025-11-01T00:00:00Z"}}}"#;
    let c = parse_commit_json(json).unwrap();
    assert_eq!(c.sha, "def5678");
    assert_eq!(c.date, t(15));
}

#[test]
fn rejects_github_error_json() {
    assert!(parse_commit_json(r#"{"message":"Not Found"}"#).is_err());
    assert!(parse_commit_json("not json").is_err());
}

/// A GitHub stand-in that counts lookups, to prove each repo is fetched once.
struct FakeGitHub {
    commits: HashMap<String, CommitInfo>,
    calls: std::sync::Mutex<Vec<String>>,
}

impl CommitSource for FakeGitHub {
    fn latest_commit(&self, repo: &RepoId) -> Result<CommitInfo, String> {
        self.calls.lock().unwrap().push(repo.to_string());
        self.commits
            .get(&repo.to_string())
            .cloned()
            .ok_or_else(|| "404 Not Found".into())
    }
}

#[cfg(unix)]
fn fake_binary(dir: &std::path::Path, name: &str, version_text: &str) {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\ncat <<'X'\n{version_text}\nX\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
fn version(repo: &str, sha: &str, ts: &str) -> String {
    format!(
        "{repo} 0.1.0\nRepository: https://github.com/sw/{repo}\nCommit: {sha}\nTimestamp: {ts}"
    )
}

#[cfg(unix)]
#[test]
fn checks_installed_binaries_end_to_end() {
    let dir = tempfile::TempDir::new().unwrap();
    let d = dir.path();
    fake_binary(
        d,
        "current",
        &version("one", "def5678", "2025-11-01T00:00:00Z"),
    );
    fake_binary(
        d,
        "current-too",
        &version("one", "def5678", "2025-11-01T00:00:00Z"),
    );
    fake_binary(
        d,
        "stale",
        &version("two", "abc1234", "2025-11-10T00:00:00Z"),
    );
    fake_binary(
        d,
        "unpulled",
        &version("two", "abc1234", "2025-11-20T00:00:00Z"),
    );
    fake_binary(
        d,
        "missing",
        &version("gone", "abc1234", "2025-11-20T00:00:00Z"),
    );
    fake_binary(d, "plain", "plain 0.1.0");
    let source = FakeGitHub {
        commits: [("sw/one", latest()), ("sw/two", latest())]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
        calls: Default::default(),
    };
    let entries = Checker::new(Some(d.to_path_buf()), true, &source)
        .run()
        .unwrap();
    let by_name: HashMap<_, _> = entries
        .iter()
        .map(|e| (e.name.as_str(), &e.status))
        .collect();
    assert_eq!(by_name["current"], &Status::UpToDate { sha_match: true });
    assert_eq!(by_name["stale"], &Status::UpdateAvailable);
    assert_eq!(by_name["unpulled"], &Status::ShaDiffers);
    assert!(matches!(by_name["missing"], Status::Unknown(r) if r.contains("404")));
    assert!(matches!(by_name["plain"], Status::Unknown(r) if r.contains("Repository")));
    assert_eq!(source.calls.lock().unwrap().len(), 3, "one lookup per repo");
    let summary = Summary::from_entries(&entries);
    assert_eq!(
        (
            summary.checked,
            summary.update_available,
            summary.sha_differs
        ),
        (6, 1, 1)
    );
    assert_eq!((summary.up_to_date, summary.unknown), (2, 2));
}

#[test]
fn missing_install_dir_is_an_error() {
    let source = FakeGitHub {
        commits: HashMap::new(),
        calls: Default::default(),
    };
    let missing = std::env::temp_dir().join("sw-install-check-does-not-exist");
    assert!(Checker::new(Some(missing), false, &source).run().is_err());
}
