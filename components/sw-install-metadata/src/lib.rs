// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Resolve a project's binary targets with `cargo metadata`.
//!
//! Cargo's own view is preferred over reading Cargo.toml by hand because it
//! includes `src/bin/*.rs` auto-discovery, workspace membership, and the
//! active target directory (`CARGO_TARGET_DIR`, `.cargo/config.toml`).
//! Every failure yields `None`, so callers can fall back to heuristics.

mod parse;
mod run;

use std::path::{Path, PathBuf};

pub use parse::parse_metadata;

/// One `bin` target of a workspace member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryTarget {
    pub name: String,
    /// Where Cargo puts the built binary for the requested profile.
    pub binary_path: PathBuf,
}

/// The binary targets of one Cargo workspace (or lone package).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoBins {
    /// Root of the workspace: where to build, and what to scan for
    /// source changes newer than a binary.
    pub workspace_root: PathBuf,
    pub targets: Vec<BinaryTarget>,
}

/// Run `cargo metadata` for `manifest` and collect its binary targets for
/// `profile` ("release" or "debug"). `None` if cargo is missing, fails, or
/// prints something unexpected.
#[must_use]
pub fn load(manifest: &Path, profile: &str) -> Option<CargoBins> {
    let json = run::cargo_metadata(manifest)?;
    parse_metadata(&json, profile)
}
