//! Copies plugins and the data they depend on into a folder that `restore` can put on another computer.
use crate::dependencies::Vendor;
use crate::files;
use crate::parameters::BACKUP_SPACE_MARGIN_BYTES;
use crate::places::{Places, PortablePath};
use crate::registry::{self, Entry};
use anyhow::{Context, Result, ensure};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tempfile::NamedTempFile;

pub const MANIFEST_NAME: &str = "manifest.json";
pub const FILES_FOLDER: &str = "files";
pub const MANIFEST_VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub system: String,
    pub vendors: Vec<String>,
    pub files: Vec<SavedFile>,
    pub registry: Vec<Entry>,
    /// Files that could not be copied, and content left where it is.
    pub not_copied: Vec<String>,
    /// How many copies of this run failed.
    #[serde(skip)]
    pub failed: usize,
}

impl Manifest {
    /// Adds what an earlier backup in the same folder had: the new entries win.
    fn with_earlier(mut self, earlier: Manifest) -> Self {
        let files: HashSet<PortablePath> = self.files.iter().map(|file| file.path.clone()).collect();
        self.files.extend(earlier.files.into_iter().filter(|file| !files.contains(&file.path)));
        let values: HashSet<_> = self.registry.iter().map(Entry::id).collect();
        self.registry.extend(earlier.registry.into_iter().filter(|entry| !values.contains(&entry.id())));
        for (mine, old) in [(&mut self.vendors, earlier.vendors), (&mut self.not_copied, earlier.not_copied)]
        {
            for text in old {
                if !mine.contains(&text) {
                    mine.push(text);
                }
            }
        }
        self
    }
}

pub fn load(package: &Path) -> Result<Manifest> {
    let path = package.join(MANIFEST_NAME);
    let bytes =
        fs::read(&path).with_context(|| format!("Not a backup folder: cannot read {}", path.display()))?;
    let manifest: Manifest = serde_json::from_slice(&bytes).context("The backup description is damaged")?;
    ensure!(
        manifest.version == MANIFEST_VERSION,
        "This backup was made by another version of the program (format {})",
        manifest.version
    );
    ensure!(
        manifest.system == std::env::consts::OS,
        "This backup is for {}, this computer runs {}: plugins are different programs on each system",
        manifest.system,
        std::env::consts::OS
    );
    Ok(manifest)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedFile {
    #[serde(flatten)]
    pub path: PortablePath,
    pub size: u64,
    pub sha256: String,
}

impl SavedFile {
    pub fn inside(&self, package: &Path) -> Option<PathBuf> {
        let place = crate::places::safe_relative(&self.path.place)?;
        let relative = crate::places::safe_relative(&self.path.relative)?;
        Some(package.join(FILES_FOLDER).join(place).join(relative))
    }
}

/// What a backup would contain; building it changes nothing.
#[derive(Debug, Default)]
pub struct Plan {
    pub vendors: Vec<String>,
    pub files: BTreeMap<PortablePath, (PathBuf, u64)>,
    pub registry: Vec<Entry>,
    pub not_copied: Vec<String>,
}

impl Plan {
    pub fn size(&self) -> u64 {
        self.files.values().map(|(_, size)| size).sum()
    }
}

/// `include_possible` adds the folders whose match with the vendor is only probable.
pub fn plan(vendors: &[&Vendor], places: &Places, include_possible: bool) -> Plan {
    let mut plan = Plan::default();
    for vendor in vendors {
        plan.vendors.push(vendor.name.clone());
        let folders = vendor.folders.iter().filter(|folder| folder.certain || include_possible);
        for source in vendor.plugin_paths.iter().chain(folders.map(|folder| &folder.path)) {
            add_source(&mut plan, source, places);
        }
        for (hive, key) in &vendor.registry_keys {
            plan.registry.extend(registry::read_vendor(hive, key, places, &mut plan.not_copied));
        }
        plan.not_copied.extend(
            vendor
                .external_content
                .iter()
                .map(|path| format!("{}: used by {}, copy it yourself", path.display(), vendor.name)),
        );
    }
    plan
}

fn add_source(plan: &mut Plan, source: &Path, places: &Places) {
    let files = if source.is_dir() {
        let tree = files::tree(source);
        plan.not_copied.extend(tree.errors);
        plan.not_copied
            .extend(tree.links.iter().map(|link| format!("{}: link, not followed", link.display())));
        tree.files
    } else {
        vec![(source.to_path_buf(), fs::metadata(source).map(|metadata| metadata.len()).unwrap_or(0))]
    };
    for (path, size) in files.into_iter().filter(|(path, _)| !files::is_mac_leftover(path)) {
        match places.to_portable(&path) {
            Some(portable) if crate::places::safe_relative(&portable.relative).is_some() => {
                plan.files.insert(portable, (path, size));
            }
            _ => plan.not_copied.push(format!("{}: name not portable", path.display())),
        }
    }
}

pub struct Control<'a> {
    pub cancelled: &'a AtomicBool,
    /// Called from several threads with (bytes done, bytes total).
    pub step: &'a (dyn Fn(u64, u64) + Sync),
}

/// Copies the files, checking each copy. Running it again continues an interrupted backup, or adds other
/// vendors to it.
pub fn run(plan: Plan, package: &Path, control: &Control) -> Result<Manifest> {
    ensure!(!holds_a_source(&plan, package), "The backup folder cannot be a folder being copied");
    let has_earlier = package.join(MANIFEST_NAME).exists();
    let earlier = has_earlier.then(|| load(package)).transpose().context("Choose an empty folder")?;
    fs::create_dir_all(package).with_context(|| format!("Cannot create {}", package.display()))?;
    let (total, free) = (plan.size(), fs4::available_space(package)?);
    let present = files::tree(&package.join(FILES_FOLDER)).size();
    ensure!(
        free + present >= total + BACKUP_SPACE_MARGIN_BYTES,
        "Not enough space: {} needed, {} free",
        files::human_size(total),
        files::human_size(free)
    );
    let done = AtomicU64::new(0);
    let copied: Vec<Result<Option<SavedFile>, String>> = plan
        .files
        .par_iter()
        .map(|(portable, (source, size))| {
            if control.cancelled.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let saved = save(portable, source, package);
            (control.step)(done.fetch_add(*size, Ordering::Relaxed) + size, total);
            saved.map(Some).map_err(|error| format!("{}: {error:#}", source.display()))
        })
        .collect();
    ensure!(!control.cancelled.load(Ordering::Relaxed), "Backup stopped: run it again to continue");

    let mut manifest = Manifest {
        version: MANIFEST_VERSION,
        system: std::env::consts::OS.to_string(),
        vendors: plan.vendors,
        files: Vec::new(),
        registry: plan.registry,
        not_copied: plan.not_copied,
        failed: 0,
    };
    for result in copied {
        match result {
            Ok(saved) => manifest.files.extend(saved),
            Err(error) => {
                manifest.failed += 1;
                manifest.not_copied.push(error);
            }
        }
    }
    if let Some(earlier) = earlier {
        manifest = manifest.with_earlier(earlier);
    }
    let path = package.join(MANIFEST_NAME);
    let write = || -> Result<()> {
        // at once or not at all: a half-written description would make the whole backup useless
        let mut file = temporary(package)?;
        file.write_all(&serde_json::to_vec_pretty(&manifest)?)?;
        file.as_file().sync_all()?;
        file.persist(&path)?;
        Ok(())
    };
    write().with_context(|| format!("Cannot write {}", path.display()))?;
    Ok(manifest)
}

/// Compares the real folders: the same one can be written in many ways, or reached through a link.
fn holds_a_source(plan: &Plan, package: &Path) -> bool {
    // a folder that does not exist yet holds nothing
    let Ok(package) = fs::canonicalize(package) else { return false };
    let folders: HashSet<&Path> = plan.files.values().filter_map(|(source, _)| source.parent()).collect();
    folders.iter().any(|folder| fs::canonicalize(folder).is_ok_and(|real| real.starts_with(&package)))
}

fn save(portable: &PortablePath, source: &Path, package: &Path) -> Result<SavedFile> {
    let mut saved = SavedFile { path: portable.clone(), size: 0, sha256: String::new() };
    let target = saved.inside(package).context("name not portable")?;
    if target.is_file() && fs::metadata(&target)?.len() == fs::metadata(source)?.len() {
        let (size, sha256) = hash(source)?;
        if hash(&target)?.1 == sha256 {
            return Ok(SavedFile { size, sha256, ..saved });
        }
    }
    (saved.size, saved.sha256) = copy_checked(source, &target, None)?;
    Ok(saved)
}

pub fn hash(path: &Path) -> Result<(u64, String)> {
    stream(path, &mut std::io::sink())
}

/// A new file with a name that nothing else has, deleted by itself if it does not become the final one.
fn temporary(folder: &Path) -> Result<NamedTempFile> {
    let made = tempfile::Builder::new().prefix(".vst3-list-").suffix(".part").tempfile_in(folder);
    made.with_context(|| format!("cannot write in {}", folder.display()))
}

/// Copies through a temporary file, read again before it gets its name: neither an interrupted copy nor a
/// wrong one can look like a good one. With `expected` (a restore) the copy must have that checksum, and
/// a file already there is never replaced.
pub fn copy_checked(source: &Path, target: &Path, expected: Option<&str>) -> Result<(u64, String)> {
    let parent = target.parent().context("no parent folder")?;
    fs::create_dir_all(parent).with_context(|| format!("cannot create {}", parent.display()))?;
    let mut partial = temporary(parent)?;
    let written = stream(source, partial.as_file_mut())?;
    ensure!(expected.is_none_or(|sum| sum == written.1), "the copy in the backup is damaged");
    let metadata = fs::metadata(source)?;
    partial.as_file().set_modified(metadata.modified()?)?;
    partial.as_file().sync_all()?;
    ensure!(hash(partial.path())? == written, "the disk did not keep the copy as it was written");
    // on macOS and Linux a program needs its permission to run
    fs::set_permissions(partial.path(), metadata.permissions())?;
    if expected.is_some() {
        partial.persist_noclobber(target)?;
    } else {
        partial.persist(target)?;
    }
    Ok(written)
}

fn stream(source: &Path, output: &mut dyn Write) -> Result<(u64, String)> {
    const BUFFER_BYTES: usize = 1 << 20;
    let mut input = File::open(source)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; BUFFER_BYTES];
    let mut size = 0;
    loop {
        let read = input.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        output.write_all(&buffer[..read])?;
        size += read as u64;
    }
    Ok((size, hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect()))
}
