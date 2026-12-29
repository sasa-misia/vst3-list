//! Walks the plugin folder and turns every plugin into one `Plugin`, reading files in parallel.
use crate::files;
use crate::metadata::{Declared, bundle, pe};
use crate::model::{ExtraFile, Format, Issue, Kind, Plugin, Scan, Source};
use crate::{checks, names};
use anyhow::{Result, ensure};
use rayon::prelude::*;
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Progress<'a> {
    /// Called from several threads with (done, total).
    pub step: &'a (dyn Fn(usize, usize) + Sync),
}

struct Candidate {
    root: PathBuf,
    path: PathBuf,
    format: Format,
    broken: bool,
}

pub fn scan(roots: &[PathBuf], progress: &Progress) -> Result<Scan> {
    let mut result = Scan { roots: roots.to_vec(), ..Scan::default() };
    let mut candidates = Vec::new();
    let mut visited = HashSet::new();
    for root in roots {
        ensure!(root.exists(), "This folder does not exist: {}", root.display());
        ensure!(root.is_dir(), "This is a file, not a folder: {}", root.display());
    }
    for root in outer_first(roots) {
        collect(root, &mut visited, &mut result, &mut candidates);
    }
    let (total, done) = (candidates.len(), AtomicUsize::new(0));
    let read: Vec<Option<Plugin>> = candidates
        .par_iter()
        .map(|candidate| {
            let plugin = read_plugin(candidate);
            (progress.step)(done.fetch_add(1, Ordering::Relaxed) + 1, total);
            plugin
        })
        .collect();
    for (candidate, plugin) in candidates.into_iter().zip(read) {
        match plugin {
            Some(plugin) => result.plugins.push(plugin),
            None => result.extra_files.push(ExtraFile {
                path: candidate.path,
                reason: "Library used by a plugin, not a plugin itself",
            }),
        }
    }
    result.plugins.sort_by_cached_key(|plugin| {
        (names::sort_key(&plugin.vendor), names::sort_key(&plugin.name), plugin.path.clone())
    });
    result.extra_files.sort_by(|a, b| a.path.cmp(&b.path));
    checks::mark_outside_vendor_folder(&mut result.plugins);
    checks::mark_duplicates(&mut result.plugins);
    Ok(result)
}

/// When a folder is inside another, the outer one tells which vendor folder a plugin is in.
fn outer_first(roots: &[PathBuf]) -> Vec<&PathBuf> {
    let mut ordered: Vec<&PathBuf> = roots.iter().collect();
    ordered.sort_by_cached_key(|root| real_path(root).components().count());
    ordered
}

/// The path itself on the drives, some virtual or on the network, that cannot tell the real one.
fn real_path(folder: &Path) -> PathBuf {
    fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf())
}

/// `visited` holds the folders already read: one given twice, or inside another, must not make every plugin
/// look like a copy of itself.
fn collect(root: &Path, visited: &mut HashSet<PathBuf>, result: &mut Scan, candidates: &mut Vec<Candidate>) {
    let mut pending = vec![root.to_path_buf()];
    while let Some(folder) = pending.pop() {
        if !visited.insert(real_path(&folder)) {
            continue;
        }
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) => {
                result.errors.push(format!("{}: {error}", folder.display()));
                continue;
            }
        };
        for entry in entries {
            let path = match entry {
                Ok(entry) => entry.path(),
                Err(error) => {
                    result.errors.push(format!("{}: {error}", folder.display()));
                    continue;
                }
            };
            if files::is_mac_leftover(&path) {
                result.extra_files.push(ExtraFile { path, reason: "Leftover of macOS, safe to delete" });
                continue;
            }
            let is_link = path.is_symlink();
            // follows the link; an error means that its target is gone
            let metadata = fs::metadata(&path);
            let is_folder = metadata.as_ref().is_ok_and(|metadata| metadata.is_dir());
            let broken = is_link && metadata.is_err();
            let mut add =
                |path, format| candidates.push(Candidate { root: root.to_path_buf(), path, format, broken });
            match (files::extension(&path).as_str(), is_folder) {
                ("vst3", true) => add(path, Format::Vst3Bundle),
                ("vst3", false) => add(path, Format::Vst3File),
                ("dll", false) => add(path, Format::Vst2),
                // a linked folder could lead back here: only plugins are followed
                (_, true) if !is_link => pending.push(path),
                (_, true) => {
                    result.extra_files.push(ExtraFile { path, reason: "Linked folder, not visited" });
                }
                _ => result.extra_files.push(ExtraFile { path, reason: "Not a plugin" }),
            }
        }
    }
}

/// `None` for a DLL that is not a plugin.
fn read_plugin(candidate: &Candidate) -> Option<Plugin> {
    let mut issues = Vec::new();
    let mut declared = Declared::default();
    let mut declared_source = Source::None;
    let mut architectures = Vec::new();
    let mut windows_file = None;
    let size;

    if candidate.broken {
        issues.push(Issue::BrokenLink);
        size = 0;
    } else if candidate.format == Format::Vst3Bundle {
        size = files::tree(&candidate.path).size();
        let bundle = bundle::inspect(&candidate.path);
        architectures = bundle.architectures;
        windows_file = bundle.windows_binary;
        if !bundle.has_binary {
            issues.push(Issue::NotAPlugin);
        }
        match bundle::declared(&candidate.path) {
            Ok(Some(found)) => (declared, declared_source) = found,
            Ok(None) => {}
            Err(error) => issues.push(Issue::Unreadable(format!("{error:#}"))),
        }
    } else {
        size = fs::metadata(&candidate.path).map(|metadata| metadata.len()).unwrap_or(0);
        windows_file = Some(candidate.path.clone());
    }

    let mut signer = None;
    let mut imports = Vec::new();
    let mut version_info = Declared::default();
    if let Some(path) = &windows_file {
        match pe::read(path) {
            Ok(info) => {
                if candidate.format == Format::Vst2 && !info.is_vst2 {
                    return None;
                }
                if candidate.format != Format::Vst2 && !info.is_vst3 {
                    issues.push(Issue::NotAPlugin);
                }
                if architectures.is_empty() {
                    architectures.push(info.architecture);
                }
                if declared.categories.is_empty() {
                    declared.categories = info.embedded_categories;
                }
                (signer, imports, version_info) = (info.signer, info.imports, info.declared);
            }
            Err(_) if candidate.format == Format::Vst2 => return None,
            Err(error) => issues.push(Issue::Unreadable(format!("{error:#}"))),
        }
    }

    let (vendor_folder, group) = folders(&candidate.root, &candidate.path);
    let identity = Identity::resolve(
        &candidate.path,
        &vendor_folder,
        (&declared, declared_source),
        &version_info,
        signer.as_deref(),
    );
    let version = declared.version.or(version_info.version);
    issues.extend(checks::identity_issues(&identity, &vendor_folder, &architectures));
    if candidate.broken || version.is_some() {
        issues.retain(|issue| *issue != Issue::NoMetadata);
    }
    let also_contains = if declared.class_names.len() > 1 { declared.class_names } else { Vec::new() };
    Some(Plugin {
        name: identity.name,
        name_source: identity.name_source,
        declared_name: identity.declared_name,
        vendor: identity.vendor,
        vendor_source: identity.vendor_source,
        declared_vendor: identity.declared_vendor,
        root: candidate.root.clone(),
        vendor_folder,
        group,
        version,
        kind: kind(&declared.categories),
        categories: declared.categories,
        format: candidate.format,
        architectures,
        sdk: declared.sdk,
        url: declared.url,
        class_ids: declared.class_ids,
        also_contains,
        imports,
        size,
        path: candidate.path.clone(),
        issues,
    })
}

fn kind(categories: &[String]) -> Kind {
    if categories.iter().any(|category| category == "Instrument") {
        Kind::Instrument
    } else if categories.iter().any(|category| category == "Fx") {
        Kind::Effect
    } else {
        Kind::Unknown
    }
}

/// `root/Vendor/Group/Sub/x.vst3` gives ("Vendor", "Group/Sub").
fn folders(root: &Path, path: &Path) -> (String, String) {
    let relative = path.parent().and_then(|parent| parent.strip_prefix(root).ok()).unwrap_or(Path::new(""));
    let mut parts = relative.components().filter_map(|component| match component {
        Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
        _ => None,
    });
    let vendor = parts.next().unwrap_or_default();
    (vendor, parts.collect::<Vec<_>>().join("/"))
}

pub struct Identity {
    pub name: String,
    pub name_source: Source,
    pub declared_name: Option<String>,
    pub vendor: String,
    pub vendor_source: Source,
    pub declared_vendor: Option<String>,
    pub is_engine: bool,
}

impl Identity {
    /// Chooses the name and the vendor to show. Order of trust for the vendor: moduleinfo.json, file
    /// properties, the folder the user sorted it into, signature (often the name of a person). A
    /// sampler engine or a template value is never taken as vendor.
    fn resolve(
        path: &Path,
        vendor_folder: &str,
        (module, module_source): (&Declared, Source),
        properties: &Declared,
        signer: Option<&str>,
    ) -> Self {
        let file_stem = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        let is_engine = [&module.name, &module.vendor, &properties.name, &properties.vendor]
            .into_iter()
            .flatten()
            .any(|value| names::is_engine(value));

        let declared_name = module
            .name
            .clone()
            .map(|name| (name, module_source))
            .or_else(|| properties.name.clone().map(|name| (name, Source::VersionInfo)));
        let (name, name_source, hidden_name) = match declared_name {
            // the metadata only improves the spelling: the file name tells products of one engine apart
            Some((declared, source)) if names::same(&declared, &file_stem) => (declared, source, None),
            Some((declared, _)) => (file_stem, Source::FileName, Some(declared)),
            None => (file_stem, Source::FileName, None),
        };

        let trusted = [
            (module.vendor.as_deref(), module_source),
            (properties.vendor.as_deref(), Source::VersionInfo),
            (Some(vendor_folder).filter(|folder| !folder.is_empty()), Source::Folder),
            (signer, Source::Signature),
        ];
        let first_declared = trusted
            .iter()
            .filter(|(_, source)| *source != Source::Folder)
            .find_map(|(vendor, _)| vendor.map(str::to_string));
        let chosen = trusted.into_iter().find_map(|(vendor, source)| {
            let usable =
                |vendor: &&str| source == Source::Folder || (!is_engine && !names::is_placeholder(vendor));
            vendor.filter(usable).map(|vendor| (vendor, source))
        });
        let (vendor, vendor_source) = match chosen {
            // same vendor: keep the user's spelling, so the list has one column per vendor
            Some((vendor, source)) if names::similar(vendor, vendor_folder) => (vendor_folder, source),
            Some((vendor, source)) => (vendor, source),
            None => ("", Source::None),
        };
        Identity {
            name,
            name_source,
            declared_name: hidden_name,
            vendor: vendor.to_string(),
            vendor_source,
            declared_vendor: first_declared,
            is_engine,
        }
    }
}
