// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Check installed binaries for missing updates.
//!
//! For each installed binary: read its build info (`--version`), look up the
//! latest commit on its GitHub repository's default branch, and compare.
//! The rule: a binary is current when it was built from the latest commit,
//! or built after the latest commit date. See [`evaluate`].

mod check;
mod github;
mod report;
mod status;

pub use check::{CheckEntry, Checker};
pub use github::{CommitInfo, CommitSource, GitHubApi, parse_commit_json};
pub use report::Summary;
pub use status::{Status, classify, evaluate};
