// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Orchestrate the check: probe binaries, look up repositories, evaluate.

use crate::github::{CommitInfo, CommitSource};
use crate::report;
use crate::status::{Status, classify};
use std::collections::HashMap;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;
use sw_install_buildinfo::{BuildInfo, RepoId, read_build_info};
use sw_install_core::Result;
use sw_install_list::{collect_binaries, get_bin_dir};

/// How many `--version` probes or GitHub lookups run at once.
const PARALLELISM: usize = 8;

/// The result of checking one installed binary.
#[derive(Debug, Clone)]
pub struct CheckEntry {
    pub name: String,
    pub build: Option<BuildInfo>,
    pub repo: Option<RepoId>,
    pub latest: Option<CommitInfo>,
    pub status: Status,
}

pub struct Checker<'a> {
    test_dir: Option<PathBuf>,
    verbose: bool,
    timeout: Duration,
    source: &'a dyn CommitSource,
}

impl<'a> Checker<'a> {
    pub fn new(test_dir: Option<PathBuf>, verbose: bool, source: &'a dyn CommitSource) -> Self {
        Self {
            test_dir,
            verbose,
            timeout: Duration::from_secs(5),
            source,
        }
    }

    /// Check every installed binary, print the report, and return the entries
    /// sorted by name. Each repository is looked up once, however many of the
    /// installed binaries come from it.
    pub fn run(&self) -> Result<Vec<CheckEntry>> {
        let bin_dir = get_bin_dir(&self.test_dir)?;
        let mut names: Vec<String> = collect_binaries(&bin_dir)?
            .into_iter()
            .map(|b| b.0)
            .collect();
        names.sort();
        let builds = par_map(&names, |n| read_build_info(&bin_dir.join(n), self.timeout));
        let mut repos: Vec<RepoId> = builds
            .iter()
            .filter_map(|b| b.as_ref().ok()?.github_repo())
            .collect();
        repos.sort();
        repos.dedup();
        let commits = par_map(&repos, |r| self.source.latest_commit(r));
        let lookups: HashMap<RepoId, _> = repos.into_iter().zip(commits).collect();
        let entries: Vec<CheckEntry> = names
            .into_iter()
            .zip(builds)
            .map(|(name, build)| CheckEntry::new(name, build, &lookups))
            .collect();
        report::print(&entries, self.verbose);
        Ok(entries)
    }
}

type Lookups = HashMap<RepoId, std::result::Result<CommitInfo, String>>;

impl CheckEntry {
    fn new(name: String, build: std::result::Result<BuildInfo, String>, lookups: &Lookups) -> Self {
        let repo = build.as_ref().ok().and_then(BuildInfo::github_repo);
        let lookup = repo.as_ref().and_then(|r| lookups.get(r));
        let status = classify(build.as_ref(), repo.as_ref(), lookup.map(|l| l.as_ref()));
        Self {
            name,
            latest: lookup.and_then(|l| l.as_ref().ok().cloned()),
            build: build.ok(),
            repo,
            status,
        }
    }
}

/// Map in parallel, at most `PARALLELISM` at a time, keeping input order.
fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let f = &f;
    items
        .chunks(PARALLELISM)
        .flat_map(|chunk| {
            thread::scope(|s| {
                let handles: Vec<_> = chunk.iter().map(|x| s.spawn(move || f(x))).collect();
                handles
                    .into_iter()
                    .map(|h| h.join().expect("worker panicked"))
                    .collect::<Vec<_>>()
            })
        })
        .collect()
}
