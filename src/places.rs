//! The folders where plugins keep their files, by a name that is valid on every computer.
use crate::names;
use directories::{BaseDirs, UserDirs};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

/// Below documents and application data, the VST3 format fixes this folder for the presets of the user.
pub const PRESETS_FOLDER: &str = "VST3 Presets";

/// A well-known folder: `name` goes in the backup, `path` is where it is on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub name: String,
    pub path: PathBuf,
    pub holds_plugins: bool,
}

impl Place {
    pub fn new(name: impl Into<String>, path: impl Into<PathBuf>, holds_plugins: bool) -> Self {
        Self { name: name.into(), path: path.into(), holds_plugins }
    }
}

/// A path written so that it can be found again on another computer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PortablePath {
    pub place: String,
    /// Always with `/`, never absolute, never with `..`.
    pub relative: String,
}

#[derive(Debug, Clone)]
pub struct Places(Vec<Place>);

impl Places {
    pub fn new(list: Vec<Place>) -> Self {
        Self(list)
    }

    /// Places of this computer, also those not created yet. A plugin folder chosen by the user gets a
    /// numbered name: on the other computer the same position means the same folder.
    pub fn detect(plugin_folders: &[PathBuf]) -> Self {
        let mut places = standard_plugin_places();
        let custom =
            plugin_folders.iter().filter(|folder| !places.iter().any(|place| same_path(&place.path, folder)));
        let custom: Vec<Place> = custom
            .enumerate()
            .map(|(index, folder)| Place::new(format!("PluginFolder{}", index + 1), folder, true))
            .collect();
        places.extend(custom);
        places.extend(system_places());
        Self(places)
    }

    pub fn all(&self) -> &[Place] {
        &self.0
    }

    /// The most specific place that contains `path`.
    pub fn to_portable(&self, path: &Path) -> Option<PortablePath> {
        let place = self
            .0
            .iter()
            .filter(|place| starts_with(path, &place.path))
            .max_by_key(|place| place.path.components().count())?;
        let relative: Vec<String> = path
            .components()
            .skip(place.path.components().count())
            .map(|component| component.as_os_str().to_string_lossy().into_owned())
            .collect();
        Some(PortablePath { place: place.name.clone(), relative: relative.join("/") })
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.iter().any(|place| place.name == name)
    }

    /// The folder of a vendor where a restore may write this file: directly below its place, never the
    /// place itself nor a folder of the system. `None` when it is refused.
    pub fn vendor_folder(&self, portable: &PortablePath) -> Option<PathBuf> {
        let place = self.0.iter().find(|place| place.name == portable.place)?;
        let relative = safe_relative(&portable.relative)?;
        let parts: Vec<Component> = relative.components().collect();
        // the standard folder of user presets has one folder per vendor
        let depth = 1 + usize::from(parts.first().is_some_and(|part| part.as_os_str() == PRESETS_FOLDER));
        let folder = parts.get(..depth)?;
        let is_vendor =
            parts.len() > depth && !names::is_system(&folder[depth - 1].as_os_str().to_string_lossy());
        (is_vendor || (place.holds_plugins && !parts.is_empty()))
            .then(|| place.path.join(folder.iter().collect::<PathBuf>()))
    }

    /// `None` when the place does not exist here or the path tries to leave it. Backups are files that
    /// anyone could have edited, so this is the only way from a manifest to the disk.
    pub fn to_local(&self, portable: &PortablePath) -> Option<PathBuf> {
        let place = self.0.iter().find(|place| place.name == portable.place)?;
        safe_relative(&portable.relative).map(|relative| place.path.join(relative))
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    starts_with(a, b) && starts_with(b, a)
}

pub fn safe_relative(relative: &str) -> Option<PathBuf> {
    // ':' would select a drive or a hidden data stream on Windows
    if relative.contains(['\\', ':', '\0']) {
        return None;
    }
    let path = PathBuf::from(relative);
    path.components().all(|component| matches!(component, Component::Normal(_))).then_some(path)
}

/// Windows and macOS ignore the case of paths.
fn starts_with(path: &Path, base: &Path) -> bool {
    let same = |a: Component, b: Component| {
        if cfg!(target_os = "linux") {
            a == b
        } else {
            a.as_os_str().to_string_lossy().to_lowercase() == b.as_os_str().to_string_lossy().to_lowercase()
        }
    };
    let mut parts = path.components();
    base.components().all(|expected| parts.next().is_some_and(|part| same(part, expected)))
}

/// Folders fixed by the VST3 format, for all users first and then for this user.
/// <https://steinbergmedia.github.io/vst3_dev_portal/pages/Technical+Documentation/Locations+Format/Plugin+Locations.html>
fn standard_plugin_places() -> Vec<Place> {
    let home = BaseDirs::new().map(|dirs| dirs.home_dir().to_path_buf());
    let mut places = Vec::new();
    let mut add = |name: &str, path: PathBuf| places.push(Place::new(name, path, true));
    if cfg!(windows) {
        add("Vst3System", environment("CommonProgramFiles", r"C:\Program Files\Common Files").join("VST3"));
        add(
            "Vst3System32",
            environment("CommonProgramFiles(x86)", r"C:\Program Files (x86)\Common Files").join("VST3"),
        );
        if let Some(dirs) = BaseDirs::new() {
            add("Vst3User", dirs.data_local_dir().join("Programs").join("Common").join("VST3"));
        }
    } else if cfg!(target_os = "macos") {
        add("Vst3System", "/Library/Audio/Plug-Ins/VST3".into());
        if let Some(home) = home {
            add("Vst3User", home.join("Library/Audio/Plug-Ins/VST3"));
        }
    } else {
        add("Vst3System", "/usr/lib/vst3".into());
        add("Vst3Local", "/usr/local/lib/vst3".into());
        if let Some(home) = home {
            add("Vst3User", home.join(".vst3"));
        }
    }
    places
}

/// The standard folders that exist here; when none does, the first, so the error names it.
fn default_plugin_folders() -> Vec<PathBuf> {
    let standard: Vec<PathBuf> = standard_plugin_places().into_iter().map(|place| place.path).collect();
    let existing: Vec<PathBuf> = standard.iter().filter(|path| path.is_dir()).cloned().collect();
    if existing.is_empty() { standard.into_iter().take(1).collect() } else { existing }
}

/// The folders to read, each once: the chosen ones, or the standard ones when none was chosen. Always
/// complete paths, so that a list says where a plugin is wherever the program was started from.
pub fn plugin_folders(chosen: Vec<PathBuf>) -> Vec<PathBuf> {
    if chosen.is_empty() {
        return default_plugin_folders();
    }
    let mut folders: Vec<PathBuf> = Vec::new();
    for folder in chosen {
        // only an empty path cannot be completed: the scan will say that it does not exist
        let folder = std::path::absolute(&folder).unwrap_or(folder);
        if !folders.iter().any(|known| same_path(known, &folder)) {
            folders.push(folder);
        }
    }
    folders
}

fn environment(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable).map_or_else(|| PathBuf::from(fallback), PathBuf::from)
}

fn system_places() -> Vec<Place> {
    let mut places = Vec::new();
    let mut add = |name: &str, path: PathBuf| places.push(Place::new(name, path, false));
    let documents = UserDirs::new().and_then(|dirs| dirs.document_dir().map(Path::to_path_buf));
    let base = BaseDirs::new();
    if cfg!(windows) {
        add("ProgramFiles", environment("ProgramFiles", r"C:\Program Files"));
        add("ProgramFilesX86", environment("ProgramFiles(x86)", r"C:\Program Files (x86)"));
        add("CommonFiles", environment("CommonProgramFiles", r"C:\Program Files\Common Files"));
        add("CommonFilesX86", environment("CommonProgramFiles(x86)", r"C:\Program Files (x86)\Common Files"));
        add("ProgramData", environment("ProgramData", r"C:\ProgramData"));
        add("PublicDocuments", environment("PUBLIC", r"C:\Users\Public").join("Documents"));
        if let Some(dirs) = &base {
            add("AppDataRoaming", dirs.config_dir().to_path_buf());
            add("AppDataLocal", dirs.data_local_dir().to_path_buf());
        }
    } else if cfg!(target_os = "macos") {
        add("SystemApplicationSupport", "/Library/Application Support".into());
        add("SystemAudioPresets", "/Library/Audio/Presets".into());
        if let Some(dirs) = &base {
            let library = dirs.home_dir().join("Library");
            add("UserApplicationSupport", library.join("Application Support"));
            add("UserAudioPresets", library.join("Audio/Presets"));
        }
    } else if let Some(dirs) = &base {
        add("UserConfig", dirs.config_dir().to_path_buf());
        add("UserData", dirs.data_dir().to_path_buf());
        add("Home", dirs.home_dir().to_path_buf());
    }
    if let Some(documents) = documents {
        add("Documents", documents);
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        Places::new(vec![Place::new("Outer", "/data", false), Place::new("Plugins", "/data/vst3", true)])
    }

    #[test]
    fn the_most_specific_place_wins_and_the_way_back_is_the_same() {
        let portable = places().to_portable(Path::new("/data/vst3/Arturia/Pigments.vst3")).unwrap();
        assert_eq!(portable.place, "Plugins");
        assert_eq!(portable.relative, "Arturia/Pigments.vst3");
        assert_eq!(places().to_local(&portable), Some("/data/vst3/Arturia/Pigments.vst3".into()));
        assert_eq!(places().to_portable(Path::new("/elsewhere/x")), None);
    }

    #[test]
    fn chosen_folders_become_complete_paths_without_repetitions() {
        let folders = plugin_folders(vec!["mine".into(), "./mine".into()]);
        assert_eq!(folders, [std::env::current_dir().unwrap().join("mine")]);
        assert!(!plugin_folders(Vec::new()).is_empty());
    }

    #[test]
    fn a_manifest_cannot_leave_its_place() {
        for relative in ["../x", "a/../../x", "/etc/passwd", "C:/Windows/x", "a\\..\\x", "a:stream"] {
            let portable = PortablePath { place: "Outer".into(), relative: relative.into() };
            assert_eq!(places().to_local(&portable), None, "{relative}");
        }
        let unknown = PortablePath { place: "Nowhere".into(), relative: "x".into() };
        assert_eq!(places().to_local(&unknown), None);
    }
}
