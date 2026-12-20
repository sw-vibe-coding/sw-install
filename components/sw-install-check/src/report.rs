// Copyright (c) 2025 Michael A Wright
// Licensed under the MIT License

//! Print check results. Entries that may need an update are always shown;
//! up-to-date and unknown entries only with `--verbose`.

use crate::check::CheckEntry;
use crate::status::Status;
use chrono::{DateTime, Local, Utc};
use std::time::SystemTime;
use sw_install_core::format_time_ago;

/// Counts of each outcome.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    pub checked: usize,
    pub update_available: usize,
    pub sha_differs: usize,
    pub up_to_date: usize,
    pub unknown: usize,
}

impl Summary {
    #[must_use]
    pub fn from_entries(entries: &[CheckEntry]) -> Self {
        let mut s = Summary {
            checked: entries.len(),
            ..Summary::default()
        };
        for e in entries {
            match e.status {
                Status::UpdateAvailable => s.update_available += 1,
                Status::ShaDiffers => s.sha_differs += 1,
                Status::UpToDate { .. } => s.up_to_date += 1,
                Status::Unknown(_) => s.unknown += 1,
            }
        }
        s
    }
}

pub fn print(entries: &[CheckEntry], verbose: bool) {
    for e in entries
        .iter()
        .filter(|e| verbose || e.status.needs_attention())
    {
        print_entry(e);
    }
    let s = Summary::from_entries(entries);
    println!(
        "Checked {}: {} update available, {} built from a different commit, {} up to date, {} unknown",
        s.checked, s.update_available, s.sha_differs, s.up_to_date, s.unknown
    );
    if !verbose && s.up_to_date + s.unknown > 0 {
        println!("(use --verbose to show up-to-date and unknown binaries)");
    }
}

fn print_entry(e: &CheckEntry) {
    let label = match &e.status {
        Status::UpdateAvailable => "UPDATE",
        Status::ShaDiffers => "SHA-DIFF",
        Status::UpToDate { .. } => "OK",
        Status::Unknown(_) => "UNKNOWN",
    };
    let repo = e.repo.as_ref().map(|r| format!("  [{r}]"));
    println!("{label:<9} {}{}", e.name, repo.unwrap_or_default());
    match &e.status {
        Status::Unknown(reason) => println!("{:<10}{reason}", ""),
        _ => print_dates(e),
    }
}

/// Build and latest-commit lines, in local time so both read in one zone.
fn print_dates(e: &CheckEntry) {
    let fmt = |t: DateTime<Utc>| t.with_timezone(&Local).format("%Y-%m-%d %H:%M:%S %z");
    let build = e.build.clone().unwrap_or_default();
    let built = build.built_at.map(|t| fmt(t).to_string());
    let sha = build.commit.unwrap_or_else(|| "no commit".into());
    let built_text = built.unwrap_or_else(|| "unknown time".into());
    println!("{:<10}built:  {built_text}  ({sha})", "");
    let Some(latest) = &e.latest else { return };
    let short = &latest.sha[..latest.sha.len().min(7)];
    let gap = match build.built_at {
        Some(b) if e.status == Status::UpdateAvailable => {
            let ago = format_time_ago(SystemTime::from(latest.date), SystemTime::from(b));
            format!("  {} newer", ago.trim_end_matches(" ago"))
        }
        _ => String::new(),
    };
    println!("{:<10}latest: {}  ({short}){gap}", "", fmt(latest.date));
}
