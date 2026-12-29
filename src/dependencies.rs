//! Finds what plugins need outside their own folder: data folders, registry, runtimes, licences.
use crate::files;
use crate::model::{Plugin, Scan};
use crate::names;
use crate::parameters::{ASK_THE_VENDOR, LICENCE_MANAGERS, MIN_FUZZY_NAME_LENGTH, VC_RUNTIME_PREFIXES};
use crate::places::{PRESETS_FOLDER, Places};
use crate::registry::{self, Data};
use anyhow::{Result, ensure};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct RelatedFolder {
    pub path: PathBuf,
    /// `true` when the folder has the vendor's name; `false` when it only resembles it, or has the
    /// name of a plugin: then the user decides.
    pub certain: bool,
    pub size: u64,
    pub files: usize,
    /// Links inside it, which a copy does not follow.
    pub links: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Vendor {
    pub name: String,
    pub plugins: Vec<String>,
    /// Places in the plugin folder to copy: the vendor folders, or the single files.
    pub plugin_paths: Vec<PathBuf>,
    pub folders: Vec<RelatedFolder>,
    /// (hive, key)
    pub registry_keys: Vec<(String, String)>,
    /// Folders to copy by hand: named in the registry but not with the name of the vendor, typically sample
    /// libraries, or behind a link.
    pub external_content: Vec<PathBuf>,
    /// Where each of `plugins` is, in the same order.
    #[serde(skip)]
    pub own_paths: Vec<PathBuf>,
    /// How many of `plugins` were chosen for a backup.
    #[serde(skip)]
    pub chosen: usize,
    /// Plugins below `plugin_paths` that were not chosen.
    #[serde(skip)]
    pub left_out: Vec<PathBuf>,
    /// Names it goes by, as written in folders and metadata.
    #[serde(skip)]
    aliases: BTreeSet<String>,
}

impl Vendor {
    pub fn data_size(&self) -> u64 {
        self.folders.iter().map(|folder| folder.size).sum()
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Inventory {
    pub vendors: Vec<Vendor>,
    pub licence_managers: Vec<String>,
    /// What to do here with those licences before leaving this computer.
    pub before_moving: Vec<String>,
    /// Plugins that need the Microsoft Visual C++ runtime.
    pub need_vc_runtime: Vec<String>,
    /// (plugin, library) not found on this computer: that plugin probably does not start here either.
    pub missing_libraries: Vec<(String, String)>,
    pub errors: Vec<String>,
}

impl Inventory {
    /// For each vendor, which plugins have one of the names asked for. No name means all of them.
    pub fn choose(&self, vendors: &[String], plugins: &[String]) -> Result<Vec<Vec<bool>>> {
        let is_in = |name: &str, wanted: &[String]| {
            wanted.is_empty() || wanted.iter().any(|wanted| names::same(name, wanted))
        };
        for wanted in vendors {
            let known = self.vendors.iter().any(|vendor| names::same(&vendor.name, wanted));
            ensure!(known, "No plugin of this vendor: {wanted}");
        }
        for wanted in plugins {
            let mut among = self.vendors.iter().filter(|vendor| is_in(&vendor.name, vendors));
            let known = among.any(|vendor| vendor.plugins.iter().any(|name| names::same(name, wanted)));
            ensure!(known, "No plugin with this name, among the vendors chosen: {wanted}");
        }
        let choice = self.vendors.iter().map(|vendor| {
            let of_vendor = is_in(&vendor.name, vendors);
            vendor.plugins.iter().map(|plugin| of_vendor && is_in(plugin, plugins)).collect()
        });
        Ok(choice.collect())
    }

    /// The vendors with a chosen plugin: `chosen` has a list for each vendor, in the order of its plugins. What
    /// is next to the plugins, such as a library they share, stays; the other plugins do not.
    pub fn only(&self, chosen: &[Vec<bool>]) -> Vec<Vendor> {
        let with_choice = || self.vendors.iter().zip(chosen);
        let paths = |wanted: bool| {
            with_choice()
                .flat_map(|(vendor, chosen)| vendor.own_paths.iter().zip(chosen))
                .filter(move |(_, chosen)| **chosen == wanted)
                .map(|(path, _)| path.clone())
        };
        let kept: BTreeSet<PathBuf> = paths(true).collect();
        let left_out: Vec<PathBuf> = paths(false).filter(|path| !kept.contains(path)).collect();
        with_choice()
            .filter(|(_, chosen)| chosen.contains(&true))
            .map(|(vendor, chosen)| Vendor {
                chosen: chosen.iter().filter(|chosen| **chosen).count(),
                left_out: left_out.clone(),
                ..vendor.clone()
            })
            .collect()
    }
}

pub fn inventory(scan: &Scan, places: &Places) -> Inventory {
    // what the scan could not read is missing from here too
    let mut result =
        Inventory { vendors: group_vendors(scan), errors: scan.errors.clone(), ..Inventory::default() };
    find_folders(&mut result, places);
    find_registry(&mut result, places);
    let programs = registry::installed_programs();
    if !cfg!(windows) {
        result.before_moving.push(
            "The managers of licences are looked for only on Windows: if you use one of these, follow its steps".into(),
        );
        let steps = LICENCE_MANAGERS.iter().filter(|(_, _, steps)| *steps != ASK_THE_VENDOR);
        result.before_moving.extend(steps.map(|(name, _, steps)| format!("{name}: {steps}")));
    }
    let managers = LICENCE_MANAGERS
        .iter()
        .filter(|(_, text, _)| programs.iter().any(|program| program.name.to_lowercase().contains(text)));
    for (name, _, before_moving) in managers {
        result.licence_managers.push((*name).to_string());
        result.before_moving.push(format!("{name}: {before_moving}"));
    }
    for plugin in &scan.plugins {
        let label = format!("{} ({})", plugin.name, plugin.vendor);
        if plugin.imports.iter().any(|dll| VC_RUNTIME_PREFIXES.iter().any(|prefix| dll.starts_with(prefix))) {
            result.need_vc_runtime.push(label.clone());
        }
        let missing = missing_libraries(plugin);
        result.missing_libraries.extend(missing.into_iter().map(|dll| (label.clone(), dll)));
    }
    result
}

fn group_vendors(scan: &Scan) -> Vec<Vendor> {
    let mut vendors: BTreeMap<String, Vendor> = BTreeMap::new();
    for plugin in &scan.plugins {
        let name = if plugin.vendor.is_empty() { "_Unknown" } else { &plugin.vendor };
        let vendor = vendors.entry(names::key(name)).or_default();
        if vendor.name.is_empty() {
            vendor.name = name.to_string();
        }
        vendor.plugins.push(plugin.name.clone());
        vendor.own_paths.push(plugin.path.clone());
        let path = if plugin.vendor_folder.is_empty() {
            plugin.path.clone()
        } else {
            plugin.root.join(&plugin.vendor_folder)
        };
        if !vendor.plugin_paths.contains(&path) {
            vendor.plugin_paths.push(path);
        }
        let declared = plugin.declared_vendor.iter().filter(|name| !names::is_engine(name));
        vendor.aliases.extend(
            [&plugin.vendor, &plugin.vendor_folder]
                .into_iter()
                .chain(declared)
                .filter(|name| !names::is_placeholder(name))
                .cloned(),
        );
    }
    vendors.into_values().collect()
}

/// Index of the vendor a folder or a registry key belongs to, and whether the match is certain.
fn owner(name: &str, vendors: &[Vendor]) -> Option<(usize, bool)> {
    let key = names::key(name);
    if names::is_system(name) {
        return None;
    }
    let certain =
        vendors.iter().position(|vendor| vendor.aliases.iter().any(|alias| names::same(alias, name)));
    if let Some(index) = certain {
        return Some((index, true));
    }
    if key.chars().count() < MIN_FUZZY_NAME_LENGTH {
        return None;
    }
    vendors
        .iter()
        .position(|vendor| {
            vendor.aliases.iter().any(|alias| names::similar(alias, name))
                || vendor.plugins.iter().any(|plugin| names::same(plugin, name))
        })
        .map(|index| (index, false))
}

fn find_folders(result: &mut Inventory, places: &Places) {
    let mut found: Vec<(usize, bool, PathBuf)> = Vec::new();
    for place in places.all().iter().filter(|place| !place.holds_plugins) {
        let mut parents = vec![place.path.clone()];
        // standard location of user presets: one folder per vendor inside it
        parents.push(place.path.join(PRESETS_FOLDER));
        for parent in parents {
            for path in subfolders(&parent, &mut result.errors) {
                match owner(&files::file_name(&path), &result.vendors) {
                    Some((index, _)) if path.is_symlink() => {
                        result.vendors[index].external_content.push(path)
                    }
                    Some((index, certain)) => found.push((index, certain, path)),
                    None => {}
                }
            }
        }
    }
    let measured: Vec<(usize, RelatedFolder, Vec<String>)> = found
        .into_par_iter()
        .map(|(index, certain, path)| {
            let tree = files::tree(&path);
            let folder = RelatedFolder {
                certain,
                size: tree.size(),
                files: tree.files.len(),
                links: tree.links,
                path,
            };
            (index, folder, tree.errors)
        })
        .collect();
    for (index, folder, errors) in measured {
        result.vendors[index].folders.push(folder);
        result.errors.extend(errors);
    }
}

/// Links to folders included.
fn subfolders(parent: &Path, errors: &mut Vec<String>) -> Vec<PathBuf> {
    let entries = match fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            errors.push(format!("{}: {error}", parent.display()));
            return Vec::new();
        }
    };
    let mut folders = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) => folders.push(entry.path()),
            Err(error) => errors.push(format!("{}: {error}", parent.display())),
        }
    }
    folders.retain(|path| path.is_dir());
    folders.sort();
    folders
}

fn find_registry(result: &mut Inventory, places: &Places) {
    for (hive, key, name) in registry::vendor_keys() {
        let Some((index, true)) = owner(&name, &result.vendors) else { continue };
        for entry in registry::read_vendor(&hive, &key, places, &mut result.errors) {
            let path = match &entry.data {
                Data::Text(text) => PathBuf::from(text),
                Data::Path { path, .. } => match places.to_local(path) {
                    Some(path) => path,
                    None => continue,
                },
                Data::Raw { .. } => continue,
            };
            let vendor = &mut result.vendors[index];
            if path.is_absolute() && path.is_dir() && !is_covered(&path, vendor, places) {
                vendor.external_content.push(path);
            }
        }
        result.vendors[index].registry_keys.push((hive, key));
    }
}

/// Already copied with the vendor, already listed, or one of the folders shared by every program.
fn is_covered(path: &Path, vendor: &Vendor, places: &Places) -> bool {
    let folders = vendor.folders.iter().filter(|folder| folder.certain).map(|folder| &folder.path);
    folders.chain(&vendor.plugin_paths).chain(&vendor.external_content).any(|known| path.starts_with(known))
        || places.all().iter().any(|place| place.path.starts_with(path))
}

/// Libraries that Windows would not find: neither in the system folder, nor next to the plugin, nor in
/// PATH. "api-ms" and "ext-ms" are virtual names resolved by Windows itself.
fn missing_libraries(plugin: &Plugin) -> Vec<String> {
    if !cfg!(windows) {
        return Vec::new();
    }
    let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let system = if plugin.architectures == ["x86"] { "SysWOW64" } else { "System32" };
    let mut folders = vec![windows.join(system), windows];
    folders.extend(plugin.path.parent().map(Path::to_path_buf));
    folders.push(plugin.path.join("Contents").join("x86_64-win"));
    folders.extend(std::env::var_os("PATH").iter().flat_map(std::env::split_paths));
    plugin
        .imports
        .iter()
        .filter(|dll| !dll.starts_with("api-ms-") && !dll.starts_with("ext-ms-"))
        .filter(|dll| !folders.iter().any(|folder| folder.join(dll).is_file()))
        .cloned()
        .collect()
}
