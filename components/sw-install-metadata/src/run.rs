// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

use std::path::Path;
use std::process::{Command, Stdio};

/// Run `cargo metadata --no-deps` from the manifest's own directory, so the
/// project's `.cargo/config.toml` applies wherever sw-install was started.
/// `--no-deps` lists workspace members only and needs no network.
pub(crate) fn cargo_metadata(manifest: &Path) -> Option<Vec<u8>> {
    let manifest = manifest.canonicalize().ok()?;
    let out = Command::new("cargo")
        .args([
            "metadata",
            "--format-version=1",
            "--no-deps",
            "--manifest-path",
        ])
        .arg(&manifest)
        .current_dir(manifest.parent()?)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then_some(out.stdout)
}
