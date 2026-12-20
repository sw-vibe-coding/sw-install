// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! The update rule, kept pure so it is easy to test and to reason about.

use crate::github::CommitInfo;
use sw_install_buildinfo::{BuildInfo, RepoId};

/// Outcome of checking one installed binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Built from the latest commit, or built after the latest commit date.
    UpToDate { sha_match: bool },
    /// Built before the latest commit: an update is likely needed.
    UpdateAvailable,
    /// Built after the latest commit date, but from a different commit
    /// (local checkout not pulled, or unpushed local commits).
    ShaDiffers,
    /// Could not decide; the reason says why.
    Unknown(String),
}

impl Status {
    /// True when the user may need to rebuild and reinstall.
    #[must_use]
    pub fn needs_attention(&self) -> bool {
        matches!(self, Status::UpdateAvailable | Status::ShaDiffers)
    }
}

/// Compare a binary's build info with the latest commit of its repository.
///
/// 1. Same commit (short SHA is a prefix of the full one): up to date.
/// 2. Built before the commit date: update available.
/// 3. Built after, but from a different commit: SHA differs.
/// 4. Built after, no commit recorded: up to date (by date).
#[must_use]
pub fn evaluate(build: &BuildInfo, latest: &CommitInfo) -> Status {
    let sha_match = build.commit.as_deref().map(|c| sha_matches(c, &latest.sha));
    match (build.built_at, sha_match) {
        (_, Some(true)) => Status::UpToDate { sha_match: true },
        (Some(built), _) if built < latest.date => Status::UpdateAvailable,
        (_, Some(false)) => Status::ShaDiffers,
        (Some(_), None) => Status::UpToDate { sha_match: false },
        (None, _) => Status::Unknown("no build timestamp or commit in --version".into()),
    }
}

fn sha_matches(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    a.len() >= 7 && b.len() >= 7 && (a.starts_with(&b) || b.starts_with(&a))
}

/// Turn the outcome of each step (probe, repo detection, lookup) into a
/// status, so every failure becomes an explained `Unknown` instead of an error.
#[must_use]
pub fn classify(
    build: Result<&BuildInfo, &String>,
    repo: Option<&RepoId>,
    lookup: Option<Result<&CommitInfo, &String>>,
) -> Status {
    let build = match build {
        Ok(b) => b,
        Err(e) => return Status::Unknown(e.clone()),
    };
    let Some(url) = build.repository.as_deref() else {
        return Status::Unknown("no Repository line in --version output".into());
    };
    if repo.is_none() {
        return Status::Unknown(format!("not a GitHub repository: {url}"));
    }
    match lookup {
        Some(Ok(latest)) => evaluate(build, latest),
        Some(Err(e)) => Status::Unknown(format!("GitHub lookup failed: {e}")),
        None => Status::Unknown("GitHub lookup not performed".into()),
    }
}
