// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Recognize GitHub repository URLs.

use std::fmt;

/// A GitHub repository, `owner/name`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RepoId {
    pub owner: String,
    pub name: String,
}

impl fmt::Display for RepoId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.owner, self.name)
    }
}

/// Parse `https://github.com/o/r`, `github.com/o/r.git`, `git@github.com:o/r`,
/// and the like. Returns `None` for repositories not hosted on GitHub.
#[must_use]
pub fn parse_github_repo(url: &str) -> Option<RepoId> {
    let url = url.trim();
    let rest = ["https://", "http://", "ssh://git@", "git@", "git://"]
        .iter()
        .find_map(|p| url.strip_prefix(p))
        .unwrap_or(url);
    let rest = rest
        .strip_prefix("www.")
        .unwrap_or(rest)
        .strip_prefix("github.com")?;
    let rest = rest.trim_start_matches([':', '/']);
    let mut parts = rest.split('/').filter(|s| !s.is_empty());
    let owner = parts.next()?;
    let name = parts.next()?.trim_end_matches(".git");
    if owner.is_empty() || name.is_empty() {
        return None;
    }
    Some(RepoId {
        owner: owner.to_string(),
        name: name.to_string(),
    })
}
