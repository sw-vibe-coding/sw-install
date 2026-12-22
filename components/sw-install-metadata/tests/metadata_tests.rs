// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Tests for resolving binary targets with cargo metadata.

use std::fs;
use std::path::{Path, PathBuf};
use sw_install_metadata::{load, parse_metadata};
use tempfile::TempDir;

const METADATA: &str = r#"{
  "target_directory": "/ws/out",
  "workspace_root": "/ws",
  "workspace_members": ["app 0.1.0 (path+file:///ws/app)", "lib 0.1.0 (path+file:///ws/lib)"],
  "packages": [
    {"id": "app 0.1.0 (path+file:///ws/app)", "targets": [
      {"name": "app", "kind": ["bin"]},
      {"name": "extra", "kind": ["bin"]},
      {"name": "build-script-build", "kind": ["custom-build"]}]},
    {"id": "lib 0.1.0 (path+file:///ws/lib)", "targets": [
      {"name": "lib", "kind": ["lib"]}]},
    {"id": "outsider 1.0.0 (registry)", "targets": [
      {"name": "outsider", "kind": ["bin"]}]}
  ]
}"#;

fn exe(path: &str) -> PathBuf {
    PathBuf::from(format!("{path}{}", std::env::consts::EXE_SUFFIX))
}

#[test]
fn parses_member_bins_under_target_directory() {
    let bins = parse_metadata(METADATA.as_bytes(), "release").unwrap();
    assert_eq!(bins.workspace_root, PathBuf::from("/ws"));
    let names: Vec<_> = bins.targets.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names,
        ["app", "extra"],
        "libs, build scripts, non-members skipped"
    );
    assert_eq!(bins.targets[0].binary_path, exe("/ws/out/release/app"));
}

#[test]
fn uses_requested_profile() {
    let bins = parse_metadata(METADATA.as_bytes(), "debug").unwrap();
    assert_eq!(bins.targets[1].binary_path, exe("/ws/out/debug/extra"));
}

#[test]
fn rejects_unexpected_output() {
    assert_eq!(parse_metadata(b"not json", "release"), None);
    assert_eq!(parse_metadata(b"{}", "release"), None);
}

fn write_package(dir: &Path, name: &str) {
    fs::create_dir_all(dir.join("src/bin")).unwrap();
    let manifest =
        format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    fs::write(dir.join("Cargo.toml"), manifest).unwrap();
    fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
    fs::write(dir.join("src/bin/helper.rs"), "fn main() {}\n").unwrap();
}

/// The test process runs from this crate's directory, so this also checks
/// that the project's own `.cargo/config.toml` applies from elsewhere.
#[test]
fn load_honors_project_cargo_config_and_src_bin() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap();
    write_package(&root, "pkg");
    fs::create_dir_all(root.join(".cargo")).unwrap();
    fs::write(
        root.join(".cargo/config.toml"),
        "[build]\ntarget-dir = \"out\"\n",
    )
    .unwrap();
    let bins = load(&root.join("Cargo.toml"), "release").expect("cargo metadata");
    let names: Vec<_> = bins.targets.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["helper", "pkg"]);
    assert_eq!(
        bins.targets[1].binary_path,
        exe(root.join("out/release/pkg").to_str().unwrap())
    );
    assert_eq!(bins.workspace_root, root);
}

#[test]
fn load_returns_none_for_broken_manifest() {
    let temp = TempDir::new().unwrap();
    fs::write(temp.path().join("Cargo.toml"), "not toml [").unwrap();
    assert_eq!(load(&temp.path().join("Cargo.toml"), "release"), None);
    assert_eq!(load(&temp.path().join("missing.toml"), "release"), None);
}
