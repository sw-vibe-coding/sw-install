// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Tests for parsing build information from `--version` output.

use chrono::{TimeZone, Utc};
use std::time::Duration;
use sw_install_buildinfo::{
    RepoId, parse_github_repo, parse_timestamp, parse_version_output, read_build_info,
};

const SW_VERSION: &str = "sw-install 0.1.0
Copyright (c) 2025 Michael A Wright
License: MIT
Repository: https://github.com/softwarewrighter/sw-install

Build Information:
  Host: myhost
  Commit: 81e457b
  Timestamp: 2025-11-16T10:00:00-0800
";

fn repo(owner: &str, name: &str) -> RepoId {
    RepoId {
        owner: owner.into(),
        name: name.into(),
    }
}

#[test]
fn parses_softwarewrighter_version_block() {
    let info = parse_version_output(SW_VERSION);
    assert_eq!(
        info.repository.as_deref(),
        Some("https://github.com/softwarewrighter/sw-install")
    );
    assert_eq!(info.commit.as_deref(), Some("81e457b"));
    let expected = Utc.with_ymd_and_hms(2025, 11, 16, 18, 0, 0).unwrap();
    assert_eq!(info.built_at, Some(expected));
    assert_eq!(
        info.github_repo(),
        Some(repo("softwarewrighter", "sw-install"))
    );
}

#[test]
fn plain_clap_version_has_no_build_info() {
    let info = parse_version_output("ask 0.1.0\n");
    assert_eq!(info.repository, None);
    assert_eq!(info.commit, None);
    assert_eq!(info.built_at, None);
}

#[test]
fn ignores_unknown_commit_values() {
    let info = parse_version_output("Commit: unknown\n");
    assert_eq!(info.commit, None);
}

#[test]
fn strips_dirty_suffix_and_lowercases() {
    let info = parse_version_output("Git Hash: ABCDEF1-dirty\n");
    assert_eq!(info.commit.as_deref(), Some("abcdef1"));
}

#[test]
fn first_value_wins() {
    let info = parse_version_output("Commit: 1111111\nCommit: 2222222\n");
    assert_eq!(info.commit.as_deref(), Some("1111111"));
}

#[test]
fn parses_github_url_forms() {
    let want = Some(repo("softwarewrighter", "ask"));
    assert_eq!(
        parse_github_repo("https://github.com/softwarewrighter/ask"),
        want
    );
    assert_eq!(
        parse_github_repo("https://github.com/softwarewrighter/ask.git"),
        want
    );
    assert_eq!(
        parse_github_repo("https://github.com/softwarewrighter/ask/"),
        want
    );
    assert_eq!(
        parse_github_repo("git@github.com:softwarewrighter/ask.git"),
        want
    );
    assert_eq!(parse_github_repo("github.com/softwarewrighter/ask"), want);
    assert_eq!(
        parse_github_repo("https://github.com/softwarewrighter/ask/tree/main"),
        want
    );
}

#[test]
fn rejects_non_github_urls() {
    assert_eq!(parse_github_repo("https://gitlab.com/a/b"), None);
    assert_eq!(parse_github_repo("https://github.com/only-owner"), None);
    assert_eq!(parse_github_repo("https://notgithub.com/a/b"), None);
}

#[test]
fn parses_timestamp_formats() {
    let want = Utc.with_ymd_and_hms(2025, 11, 16, 18, 0, 0).unwrap();
    assert_eq!(parse_timestamp("2025-11-16T10:00:00-0800"), Some(want));
    assert_eq!(parse_timestamp("2025-11-16T10:00:00-08:00"), Some(want));
    assert_eq!(parse_timestamp("2025-11-16T18:00:00Z"), Some(want));
    assert_eq!(parse_timestamp("2025-11-16 18:00:00 UTC"), Some(want));
    assert_eq!(parse_timestamp("2025-11-16 10:00:00 -0800"), Some(want));
    assert_eq!(parse_timestamp("1763316000"), Some(want));
    assert_eq!(parse_timestamp("not a date"), None);
}

// Tests that write then exec a script run serially: a parallel test's fork
// can inherit the still-open write handle and make exec fail with ETXTBSY.
#[cfg(unix)]
#[test]
#[serial_test::serial]
fn reads_build_info_from_script() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join("fake");
    std::fs::write(&path, format!("#!/bin/sh\ncat <<'X'\n{SW_VERSION}X\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let info = read_build_info(&path, Duration::from_secs(5)).unwrap();
    assert_eq!(info.commit.as_deref(), Some("81e457b"));
}

#[cfg(unix)]
#[test]
#[serial_test::serial]
fn times_out_on_hanging_binary() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join("hang");
    std::fs::write(&path, "#!/bin/sh\nexec sleep 30\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let err = read_build_info(&path, Duration::from_millis(200)).unwrap_err();
    assert!(err.contains("timed out"), "{err}");
}
