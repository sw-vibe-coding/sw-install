// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

use crate::{BinaryTarget, CargoBins};
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Parse `cargo metadata --format-version=1` output into binary targets of
/// workspace members, with binary paths under the active target directory,
/// sorted by name so install order and output are deterministic.
#[must_use]
pub fn parse_metadata(json: &[u8], profile: &str) -> Option<CargoBins> {
    let v: Value = serde_json::from_slice(json).ok()?;
    let target_dir = PathBuf::from(v["target_directory"].as_str()?);
    let workspace_root = PathBuf::from(v["workspace_root"].as_str()?);
    let members: HashSet<&str> = v["workspace_members"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut targets: Vec<BinaryTarget> = v["packages"]
        .as_array()?
        .iter()
        .filter(|p| p["id"].as_str().is_some_and(|id| members.contains(id)))
        .flat_map(bin_names)
        .map(|name| BinaryTarget {
            binary_path: binary_path(&target_dir, profile, &name),
            name,
        })
        .collect();
    targets.sort_by(|a, b| a.name.cmp(&b.name));
    Some(CargoBins {
        workspace_root,
        targets,
    })
}

fn bin_names(package: &Value) -> Vec<String> {
    let is_bin = |t: &&Value| {
        t["kind"]
            .as_array()
            .is_some_and(|k| k.iter().any(|k| k == "bin"))
    };
    package["targets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(is_bin)
        .filter_map(|t| t["name"].as_str().map(String::from))
        .collect()
}

fn binary_path(target_dir: &Path, profile: &str, name: &str) -> PathBuf {
    let file_name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    target_dir.join(profile).join(file_name)
}
