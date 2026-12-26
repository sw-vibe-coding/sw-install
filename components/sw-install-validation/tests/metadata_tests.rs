// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Validation through cargo metadata: binary paths, freshness, build dirs.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use sw_install_core::{InstallConfig, InstallError, NormalOutput};
use sw_install_validation::Validator;
use tempfile::TempDir;

fn config(project: &Path, bins: &[&str]) -> InstallConfig {
    let bins = bins.iter().map(|b| b.to_string()).collect();
    InstallConfig::new(
        project.to_path_buf(),
        None,
        bins,
        false,
        false,
        false,
        false,
        None,
    )
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn package(dir: &Path, name: &str, main: bool, deps: &str) {
    let manifest =
        format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{deps}");
    write(&dir.join("Cargo.toml"), &manifest);
    let src = if main { "src/main.rs" } else { "src/lib.rs" };
    write(&dir.join(src), "fn main() {}\n");
}

/// Fake built binary, dated after every source file.
fn fake_binary(path: &Path) {
    write(path, "fake binary");
    let later = SystemTime::now() + Duration::from_secs(60);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(later)
        .unwrap();
}

/// `app` depends on `corelib`, both workspace members.
fn workspace(root: &Path) {
    write(
        &root.join("Cargo.toml"),
        "[workspace]\nresolver = \"2\"\nmembers = [\"app\", \"corelib\"]\n",
    );
    package(
        &root.join("app"),
        "app",
        true,
        "[dependencies]\ncorelib = { path = \"../corelib\" }\n",
    );
    package(&root.join("corelib"), "corelib", false, "");
}

#[test]
fn installs_selected_bins_from_active_target_dir() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap();
    workspace(&root);
    package(&root.join("tool"), "tool", true, "");
    let members = "[workspace]\nresolver = \"2\"\nmembers = [\"app\", \"corelib\", \"tool\"]\n";
    write(&root.join("Cargo.toml"), members);
    fake_binary(&root.join("target/release/app"));
    fake_binary(&root.join("target/release/tool"));
    let cfg = config(&root, &["tool", "app"]);
    let result = Validator::new(&cfg, &NormalOutput::default())
        .validate()
        .unwrap();
    let names: Vec<_> = result.binaries.iter().map(|b| b.0.as_str()).collect();
    assert_eq!(names, ["tool", "app"], "order of --bin is kept");
    assert_eq!(result.binaries[0].1, root.join("target/release/tool"));
    assert_eq!(result.build_dir, root);
}

/// Regression: freshness must scan the workspace, not only the bin's package.
#[test]
fn edited_library_crate_marks_binary_outdated() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap();
    workspace(&root);
    fake_binary(&root.join("target/release/app"));
    let lib = root.join("corelib/src/lib.rs");
    let even_later = SystemTime::now() + Duration::from_secs(120);
    fs::File::options()
        .write(true)
        .open(&lib)
        .unwrap()
        .set_modified(even_later)
        .unwrap();
    let cfg = config(&root, &[]);
    let err = Validator::new(&cfg, &NormalOutput::default())
        .validate()
        .unwrap_err();
    assert!(matches!(err, InstallError::BinaryOutdated(_)), "{err}");
}

/// Regression: the project's `.cargo/config.toml` applies although the
/// test runs from this crate's directory, not the project's.
#[test]
fn honors_project_cargo_config_target_dir() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap();
    package(&root, "pkg", true, "");
    write(
        &root.join(".cargo/config.toml"),
        "[build]\ntarget-dir = \"build-out\"\n",
    );
    fake_binary(&root.join("build-out/release/pkg"));
    let cfg = config(&root, &[]);
    let result = Validator::new(&cfg, &NormalOutput::default())
        .validate()
        .unwrap();
    assert_eq!(result.binaries[0].1, root.join("build-out/release/pkg"));
}

#[test]
fn build_dirs_cover_every_component_with_bins() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap();
    package(&root.join("components/zeta"), "zeta", true, "");
    package(&root.join("components/alpha"), "alpha", true, "");
    package(&root.join("components/libonly"), "libonly", false, "");
    let cfg = config(&root, &[]);
    let dirs = Validator::new(&cfg, &NormalOutput::default())
        .detect_build_dirs()
        .unwrap();
    let want: Vec<PathBuf> = ["alpha", "zeta"]
        .iter()
        .map(|c| root.join("components").join(c))
        .collect();
    assert_eq!(dirs, want);
}
