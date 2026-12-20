// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Run a binary's `--version` with a timeout, so a misbehaving binary
//! (one that ignores the flag and waits on input, say) cannot hang the check.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(20);

pub fn run_version(binary: &Path, timeout: Duration) -> Result<String, String> {
    let mut child = Command::new(binary)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not run --version: {e}"))?;
    wait_with_timeout(&mut child, timeout)?;
    Ok(collect_output(&mut child))
}

fn wait_with_timeout(child: &mut Child, timeout: Duration) -> Result<(), String> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return Ok(()),
            Ok(None) if start.elapsed() < timeout => thread::sleep(POLL),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("--version timed out after {}s", timeout.as_secs()));
            }
            Err(e) => return Err(format!("--version failed: {e}")),
        }
    }
}

/// Some tools print version information to stderr; take both streams.
fn collect_output(child: &mut Child) -> String {
    let mut text = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut text);
    }
    if let Some(mut err) = child.stderr.take() {
        let _ = err.read_to_string(&mut text);
    }
    text
}
