// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Validate using Cargo's own view of the project (see sw-install-metadata).
//! Returns `None` when Cargo metadata is unavailable, so the caller falls
//! back to Cargo.toml heuristics.

use crate::{ValidationResult, Validator, source};
use std::path::{Path, PathBuf};
use sw_install_core::{InstallError, Result};
use sw_install_metadata::CargoBins;

/// Every workspace under the project that has binary targets: the root
/// manifest, or else each `components/*/Cargo.toml`, in sorted order.
pub(crate) fn load_all(validator: &Validator) -> Vec<CargoBins> {
    let profile = if validator.config.use_debug {
        "debug"
    } else {
        "release"
    };
    manifest_paths(&validator.config.project_path)
        .iter()
        .filter_map(|m| sw_install_metadata::load(m, profile))
        .filter(|bins| !bins.targets.is_empty())
        .collect()
}

pub(crate) fn validate_from_metadata(validator: &Validator) -> Result<Option<ValidationResult>> {
    let all = load_all(validator);
    let Some(first) = all.first() else {
        return Ok(None);
    };
    let names = all
        .iter()
        .flat_map(|b| b.targets.iter().map(|t| t.name.clone()));
    let filtered = validator.apply_bin_filter(names.collect())?;
    validator
        .output
        .info(&format!("Binaries: {}", filtered.join(", ")));
    let binaries = filtered
        .iter()
        .map(|name| resolve(&all, name))
        .collect::<Result<Vec<_>>>()?;
    let build_dir = first.workspace_root.clone();
    Ok(Some(ValidationResult {
        binaries,
        build_dir,
    }))
}

/// Find a binary's built path and check it exists and is fresh. Freshness
/// scans the whole workspace, so an edited library crate marks a binary
/// that depends on it as outdated.
fn resolve(all: &[CargoBins], name: &str) -> Result<(String, PathBuf)> {
    let (root, target) = all
        .iter()
        .find_map(|b| {
            Some((
                &b.workspace_root,
                b.targets.iter().find(|t| t.name == name)?,
            ))
        })
        .ok_or_else(|| InstallError::BinaryNotInWorkspace(name.to_string()))?;
    source::validate_binary_path(&target.binary_path, root)?;
    Ok((name.to_string(), target.binary_path.clone()))
}

fn manifest_paths(project_path: &Path) -> Vec<PathBuf> {
    let direct = project_path.join("Cargo.toml");
    if direct.exists() {
        return vec![direct];
    }
    let Ok(entries) = std::fs::read_dir(project_path.join("components")) else {
        return Vec::new();
    };
    let mut manifests: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path().join("Cargo.toml"))
        .filter(|m| m.exists())
        .collect();
    manifests.sort();
    manifests
}
