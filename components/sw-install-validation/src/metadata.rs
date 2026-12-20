// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Resolve installable binaries via `cargo metadata`.
//!
//! Metadata resolution is preferred because it reflects Cargo's own target
//! discovery (including `src/bin/*.rs` auto-discovery) and the active
//! workspace target directory. When `cargo metadata` cannot be collected,
//! callers fall back to Cargo.toml heuristics.

use crate::{ValidationResult, Validator, source};
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use sw_install_core::{InstallError, Result};

#[derive(Debug, Clone)]
struct BinaryTarget {
    name: String,
    source_root: PathBuf,
    source_binary_path: PathBuf,
}

pub(crate) fn validate_from_metadata(validator: &Validator) -> Result<Option<ValidationResult>> {
    let manifests = find_manifest_paths(&validator.config.project_path);
    if manifests.is_empty() {
        return Ok(None);
    }

    let mut targets = Vec::new();
    let mut build_dir = None;
    for manifest in manifests {
        if let Some((metadata_targets, workspace_root)) = collect_targets(validator, &manifest)? {
            if build_dir.is_none() && !metadata_targets.is_empty() {
                build_dir = Some(workspace_root);
            }
            targets.extend(metadata_targets);
        }
    }

    if targets.is_empty() {
        return Ok(None);
    }

    let names = targets.iter().map(|target| target.name.clone()).collect();
    let filtered = validator.apply_bin_filter(names)?;
    validator
        .output
        .info(&format!("Binaries: {}", filtered.join(", ")));

    let mut binaries = Vec::new();
    for name in &filtered {
        let target = targets
            .iter()
            .find(|target| &target.name == name)
            .expect("filtered names are drawn from targets");
        source::validate_binary_path(&target.source_binary_path, &target.source_root)?;
        binaries.push((name.clone(), target.source_binary_path.clone()));
    }
    Ok(Some(ValidationResult {
        binaries,
        build_dir: build_dir.unwrap_or_else(|| validator.config.project_path.clone()),
    }))
}

fn find_manifest_paths(project_path: &Path) -> Vec<PathBuf> {
    let direct = project_path.join("Cargo.toml");
    if direct.exists() {
        return vec![direct];
    }

    let components = project_path.join("components");
    let Ok(entries) = std::fs::read_dir(components) else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("Cargo.toml"))
        .filter(|manifest| manifest.exists())
        .collect()
}

fn collect_targets(
    validator: &Validator,
    manifest_path: &Path,
) -> Result<Option<(Vec<BinaryTarget>, PathBuf)>> {
    let output = match Command::new("cargo")
        .arg("metadata")
        .arg("--format-version=1")
        .arg("--no-deps")
        .arg("--manifest-path")
        .arg(manifest_path)
        .output()
    {
        Ok(output) => output,
        // Cargo is unavailable: fall back to Cargo.toml heuristics.
        Err(_) => return Ok(None),
    };

    if !output.status.success() {
        return Ok(None);
    }

    let metadata: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| InstallError::CargoTomlParse(e.to_string()))?;
    let Some(target_directory) = metadata
        .get("target_directory")
        .and_then(|v| v.as_str())
        .map(PathBuf::from)
    else {
        return Ok(None);
    };
    let workspace_root = metadata
        .get("workspace_root")
        .and_then(|v| v.as_str())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            manifest_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_default()
        });
    let workspace_members = workspace_members(&metadata);
    let profile = if validator.config.use_debug {
        "debug"
    } else {
        "release"
    };

    let mut targets = Vec::new();
    let Some(packages) = metadata.get("packages").and_then(|v| v.as_array()) else {
        return Ok(Some((targets, workspace_root)));
    };

    for package in packages {
        let Some(package_id) = package.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        if !workspace_members.contains(package_id) {
            continue;
        }
        let Some(manifest) = package.get("manifest_path").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(package_targets) = package.get("targets").and_then(|v| v.as_array()) else {
            continue;
        };
        let source_root = PathBuf::from(manifest)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| validator.config.project_path.clone());
        for target in package_targets {
            if !is_bin_target(target) {
                continue;
            }
            if let Some(name) = target.get("name").and_then(|v| v.as_str()) {
                targets.push(BinaryTarget {
                    name: name.to_string(),
                    source_root: source_root.clone(),
                    source_binary_path: binary_path(&target_directory, profile, name),
                });
            }
        }
    }

    Ok(Some((targets, workspace_root)))
}

fn workspace_members(metadata: &Value) -> HashSet<String> {
    metadata
        .get("workspace_members")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str())
        .map(String::from)
        .collect()
}

fn is_bin_target(target: &Value) -> bool {
    target
        .get("kind")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .any(|kind| kind.as_str() == Some("bin"))
}

fn binary_path(target_directory: &Path, profile: &str, name: &str) -> PathBuf {
    let mut file_name = name.to_string();
    file_name.push_str(std::env::consts::EXE_SUFFIX);
    target_directory.join(profile).join(file_name)
}

#[cfg(test)]
mod tests {
    use super::validate_from_metadata;
    use std::fs;
    use sw_install_core::{InstallConfig, NormalOutput};
    use tempfile::TempDir;

    use crate::Validator;

    #[test]
    fn validates_selected_workspace_binaries_from_active_target_dir() {
        let temp = TempDir::new().unwrap();
        write_workspace(temp.path());
        write_bin_crate(&temp.path().join("crates").join("repl"), "mlpl-repl");
        write_bin_crate(&temp.path().join("crates").join("serve"), "mlpl-serve");
        write_fake_binary(&temp.path().join("target").join("release"), "mlpl-repl");
        write_fake_binary(&temp.path().join("target").join("release"), "mlpl-serve");

        let config = InstallConfig::new(
            temp.path().to_path_buf(),
            None,
            vec!["mlpl-repl".to_string(), "mlpl-serve".to_string()],
            false,
            false,
            false,
            false,
            None,
        );
        let output = NormalOutput::default();
        let validator = Validator::new(&config, &output);

        let result = validate_from_metadata(&validator).unwrap().unwrap();

        assert_eq!(result.binaries.len(), 2);
        assert_eq!(result.binaries[0].0, "mlpl-repl");
        assert_eq!(
            result.binaries[0].1,
            temp.path().join("target").join("release").join("mlpl-repl")
        );
        assert_eq!(result.binaries[1].0, "mlpl-serve");
        assert_eq!(
            result.binaries[1].1,
            temp.path()
                .join("target")
                .join("release")
                .join("mlpl-serve")
        );
        assert_eq!(result.build_dir, temp.path().to_path_buf());
    }

    #[test]
    fn returns_none_when_no_manifests_exist() {
        let temp = TempDir::new().unwrap();

        let config = InstallConfig::new(
            temp.path().to_path_buf(),
            None,
            vec![],
            false,
            false,
            false,
            false,
            None,
        );
        let output = NormalOutput::default();
        let validator = Validator::new(&config, &output);

        let result = validate_from_metadata(&validator).unwrap();
        assert!(result.is_none());
    }

    fn write_workspace(root: &std::path::Path) {
        fs::write(
            root.join("Cargo.toml"),
            r#"[workspace]
resolver = "2"
members = ["crates/repl", "crates/serve"]
"#,
        )
        .unwrap();
    }

    fn write_bin_crate(root: &std::path::Path, name: &str) {
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("Cargo.toml"),
            format!(
                r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2021"
"#
            ),
        )
        .unwrap();
        fs::write(root.join("src").join("main.rs"), "fn main() {}\n").unwrap();
    }

    fn write_fake_binary(target_dir: &std::path::Path, name: &str) {
        fs::create_dir_all(target_dir).unwrap();
        fs::write(target_dir.join(name), "fake binary").unwrap();
    }
}
