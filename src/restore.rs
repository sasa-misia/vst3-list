//! Puts a backup back in place, on this or another computer, without ever replacing a different file.
pub use crate::backup::load;
use crate::backup::{Control, Manifest, SavedFile, copy_checked, hash};
use crate::places::Places;
use crate::registry;
use anyhow::{Context, Result};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// What a restore would do; building it changes nothing.
#[derive(Debug, Default)]
pub struct Plan {
    pub create: Vec<(SavedFile, PathBuf)>,
    pub already_there: usize,
    /// Files present with other content: they are kept.
    pub different: Vec<PathBuf>,
    /// Vendor folders and registry keys that would be written, to look at before saying yes.
    pub destinations: BTreeSet<String>,
    /// What has no place here, with the reason: an unknown plugin folder, or a tampered backup.
    pub refused: Vec<String>,
    pub registry: Vec<registry::Entry>,
}

impl Plan {
    pub fn size(&self) -> u64 {
        self.create.iter().map(|(file, _)| file.size).sum()
    }
}

#[derive(Debug, Default)]
pub struct Report {
    pub files: usize,
    pub registry_values: usize,
    pub registry_kept: usize,
    pub errors: Vec<String>,
}

pub fn plan(manifest: Manifest, places: &Places) -> Plan {
    let mut plan = Plan::default();
    let mut refused: BTreeMap<String, usize> = BTreeMap::new();
    for file in manifest.files {
        let name = format!("{}/{}", file.path.place, file.path.relative);
        if !places.has(&file.path.place) {
            let why = format!(
                "{}: a plugin folder that you had chosen. Choose the one to use here, then restore again",
                file.path.place
            );
            *refused.entry(why).or_default() += 1;
            continue;
        }
        let (Some(target), Some(folder)) = (places.to_local(&file.path), places.vendor_folder(&file.path))
        else {
            *refused.entry(format!("{name}: outside the folders of vendors")).or_default() += 1;
            continue;
        };
        // the entry itself, not what a link leads to: a link to an unplugged disk is not a free place
        match fs::symlink_metadata(&target) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                plan.destinations.insert(folder.display().to_string());
                plan.create.push((file, target));
            }
            Err(error) => *refused.entry(format!("{name}: {error}")).or_default() += 1,
            Ok(_) if is_same(&target, &file) => plan.already_there += 1,
            Ok(_) => plan.different.push(target),
        }
    }
    for entry in manifest.registry {
        let name = format!("{}\\{}", entry.hive, entry.key);
        if registry::is_allowed(&entry.hive, &entry.key) {
            plan.destinations.insert(registry::vendor_key(&entry));
            plan.registry.push(entry);
        } else {
            *refused.entry(format!("{name}: not a key of a vendor")).or_default() += 1;
        }
    }
    plan.refused = refused
        .into_iter()
        .map(|(why, count)| if count > 1 { format!("{why} ({count} files)") } else { why })
        .collect();
    plan
}

fn is_same(target: &Path, file: &SavedFile) -> bool {
    fs::metadata(target).is_ok_and(|existing| existing.len() == file.size)
        && hash(target).is_ok_and(|(_, sum)| sum == file.sha256)
}

pub fn run(plan: Plan, package: &Path, places: &Places, control: &Control) -> Report {
    let (total, done) = (plan.size(), AtomicU64::new(0));
    let results: Vec<Option<Result<(), String>>> = plan
        .create
        .par_iter()
        .map(|(file, target)| {
            if control.cancelled.load(Ordering::Relaxed) {
                return None;
            }
            let result = put(file, package, target);
            (control.step)(done.fetch_add(file.size, Ordering::Relaxed) + file.size, total);
            Some(result.map_err(|error| format!("{}: {error:#}", target.display())))
        })
        .collect();
    let not_restored = plan.refused.iter().map(|refused| format!("Not restored: {refused}"));
    let mut report = Report { errors: not_restored.collect(), ..Report::default() };
    for result in results.into_iter().flatten() {
        match result {
            Ok(()) => report.files += 1,
            Err(error) => report.errors.push(error),
        }
    }
    if control.cancelled.load(Ordering::Relaxed) {
        report.errors.push("Stopped: run it again to continue".into());
        return report;
    }
    for entry in &plan.registry {
        match registry::write(entry, places) {
            Ok(true) => report.registry_values += 1,
            Ok(false) => report.registry_kept += 1,
            Err(error) => report.errors.push(format!("{error:#}")),
        }
    }
    report
}

fn put(file: &SavedFile, package: &Path, target: &Path) -> Result<()> {
    let source = file.inside(package).context("path not valid")?;
    copy_checked(&source, target, Some(&file.sha256))?;
    Ok(())
}
