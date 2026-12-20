// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Read build metadata from installed binaries.
//!
//! softwarewrighter tools print a "Build Information" block from `--version`:
//!
//! ```text
//! Repository: https://github.com/softwarewrighter/sw-install
//! Commit: 81e457b
//! Timestamp: 2025-11-16T10:00:00-0800
//! ```
//!
//! This crate runs the binary (with a timeout), and parses that block into
//! a [`BuildInfo`].

mod parse;
mod probe;
mod repo;
mod time;

use chrono::{DateTime, Utc};
use std::path::Path;
use std::time::Duration;

pub use parse::parse_version_output;
pub use repo::{RepoId, parse_github_repo};
pub use time::parse_timestamp;

/// Build metadata reported by a binary's `--version` output.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuildInfo {
    /// Repository URL exactly as reported.
    pub repository: Option<String>,
    /// Commit SHA (short or full) the binary was built from.
    pub commit: Option<String>,
    /// When the binary was built.
    pub built_at: Option<DateTime<Utc>>,
}

impl BuildInfo {
    /// The GitHub owner/name, if the repository is hosted on GitHub.
    #[must_use]
    pub fn github_repo(&self) -> Option<RepoId> {
        self.repository.as_deref().and_then(parse_github_repo)
    }
}

/// Run `<binary> --version` and parse its build information.
pub fn read_build_info(binary: &Path, timeout: Duration) -> Result<BuildInfo, String> {
    let text = probe::run_version(binary, timeout)?;
    Ok(parse_version_output(&text))
}
