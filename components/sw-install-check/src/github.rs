// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Look up the latest commit on a GitHub repository's default branch.
//!
//! Uses the `gh` CLI when it works (it handles auth and private repos), and
//! falls back to `curl` against the REST API, sending `GITHUB_TOKEN` or
//! `GH_TOKEN` if set. Shelling out keeps TLS, proxies and credentials in
//! tools the user already configured, and adds no HTTP stack to this crate.

use chrono::{DateTime, Utc};
use std::io::Write;
use std::process::{Command, Output, Stdio};
use sw_install_buildinfo::{RepoId, parse_timestamp};

/// The head commit of a repository's default branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitInfo {
    pub sha: String,
    /// Committer date: when the commit landed on the branch.
    pub date: DateTime<Utc>,
}

/// Where latest-commit information comes from (GitHub, or a test double).
pub trait CommitSource: Sync {
    fn latest_commit(&self, repo: &RepoId) -> Result<CommitInfo, String>;
}

/// The real GitHub source: `gh api`, then `curl`.
#[derive(Debug, Default, Clone, Copy)]
pub struct GitHubApi;

impl CommitSource for GitHubApi {
    fn latest_commit(&self, repo: &RepoId) -> Result<CommitInfo, String> {
        let path = format!("repos/{}/{}/commits/HEAD", repo.owner, repo.name);
        let mut gh = Command::new("gh");
        gh.args(["api", "-H", "Accept: application/vnd.github+json", &path]);
        let mut curl = Command::new("curl");
        let url = format!("https://api.github.com/{path}");
        curl.args(["-sSfL", "--max-time", "20", "-H", "@-", &url]);
        // curl reads its headers on stdin (`-H @-`), so a token never appears
        // on the command line, where other users could see it in `ps`.
        let mut headers = String::from("Accept: application/vnd.github+json\n");
        if let Ok(t) = std::env::var("GITHUB_TOKEN").or_else(|_| std::env::var("GH_TOKEN")) {
            headers.push_str(&format!("Authorization: Bearer {t}\n"));
        }
        let json = run(gh, "").or_else(|gh_err| {
            run(curl, &headers).map_err(|curl_err| format!("gh: {gh_err}; curl: {curl_err}"))
        })?;
        parse_commit_json(&json)
    }
}

/// Extract `sha` and `commit.committer.date` from a commits API response.
pub fn parse_commit_json(json: &str) -> Result<CommitInfo, String> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("bad JSON from GitHub: {e}"))?;
    let sha = v["sha"].as_str().ok_or("no sha in GitHub response")?;
    let date = v["commit"]["committer"]["date"]
        .as_str()
        .and_then(parse_timestamp)
        .ok_or("no commit date in GitHub response")?;
    Ok(CommitInfo {
        sha: sha.to_lowercase(),
        date,
    })
}

/// Run a command with `input` on stdin; return stdout, or a short error.
fn run(mut cmd: Command, input: &str) -> Result<String, String> {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("not available ({e})"))?;
    if let Some(mut pipe) = child.stdin.take() {
        let _ = pipe.write_all(input.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    Err(error_line(&out))
}

/// The first non-empty line of stderr (else stdout), without the tool's own
/// `gh: `/`curl: ` prefix, capped so one failure cannot flood the report.
fn error_line(out: &Output) -> String {
    let bytes = if out.stderr.is_empty() {
        &out.stdout
    } else {
        &out.stderr
    };
    let text = String::from_utf8_lossy(bytes);
    let line = text
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("failed");
    let line = line
        .trim()
        .trim_start_matches("gh: ")
        .trim_start_matches("curl: ");
    line.chars().take(100).collect()
}
