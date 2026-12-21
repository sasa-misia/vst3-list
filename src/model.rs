//! What the program knows about a plugin: the one model every reader fills and every output uses.
use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum Format {
    Vst3Bundle,
    Vst3File,
    Vst2,
}

impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Format::Vst3Bundle => "VST3 (folder)",
            Format::Vst3File => "VST3",
            Format::Vst2 => "VST2",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Kind {
    Instrument,
    Effect,
    /// The metadata does not say; it is never guessed from the name.
    Unknown,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Instrument => "Instrument",
            Kind::Effect => "Effect",
            Kind::Unknown => "",
        }
    }
}

/// Where a value was read, so that every output can say how reliable it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Source {
    ModuleInfo,
    InfoPlist,
    VersionInfo,
    Signature,
    Folder,
    FileName,
    None,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::ModuleInfo => "moduleinfo.json",
            Source::InfoPlist => "Info.plist",
            Source::VersionInfo => "file properties",
            Source::Signature => "digital signature (not verified)",
            Source::Folder => "folder name",
            Source::FileName => "file name",
            Source::None => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Issue {
    BrokenLink,
    Unreadable(String),
    NotAPlugin,
    NoMetadata,
    OutsideVendorFolder,
    VendorDiffersFromFolder,
    NameDiffersFromFile,
    Only32Bit,
    Duplicate(String),
}

impl Issue {
    pub fn text(&self) -> String {
        match self {
            Issue::BrokenLink => "Link to a file that no longer exists".into(),
            Issue::Unreadable(why) => format!("Cannot be read: {why}"),
            Issue::NotAPlugin => "Has the extension of a plugin but not its entry point".into(),
            Issue::NoMetadata => "Declares no vendor and no version".into(),
            Issue::OutsideVendorFolder => "Not inside a vendor folder".into(),
            Issue::VendorDiffersFromFolder => "The declared vendor differs from the folder".into(),
            Issue::NameDiffersFromFile => "The declared name differs from the file name".into(),
            Issue::Only32Bit => "32-bit only: modern DAWs do not load it".into(),
            Issue::Duplicate(other) => format!("Same plugin also in: {other}"),
        }
    }

    /// Needs the user's attention, as opposed to a detail worth knowing.
    pub fn is_problem(&self) -> bool {
        !matches!(self, Issue::NameDiffersFromFile | Issue::VendorDiffersFromFolder | Issue::NoMetadata)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Plugin {
    pub name: String,
    pub name_source: Source,
    /// Name in the metadata, when it is not the one shown (often the sampler engine).
    pub declared_name: Option<String>,
    pub vendor: String,
    pub vendor_source: Source,
    pub declared_vendor: Option<String>,
    /// Scanned folder it was found in.
    pub root: PathBuf,
    /// First folder below the scanned one; empty when the plugin is directly inside it.
    pub vendor_folder: String,
    /// Remaining folders, e.g. "Delay" in `MeldaProduction/Delay`.
    pub group: String,
    pub version: Option<String>,
    pub kind: Kind,
    pub categories: Vec<String>,
    pub format: Format,
    pub architectures: Vec<String>,
    pub sdk: Option<String>,
    pub url: Option<String>,
    /// VST3 class identifiers: the same one means the same plugin for a DAW.
    pub class_ids: Vec<String>,
    /// Other plugins inside the same file ("shells").
    pub also_contains: Vec<String>,
    /// DLLs the plugin needs to start.
    pub imports: Vec<String>,
    pub size: u64,
    pub path: PathBuf,
    pub issues: Vec<Issue>,
}

impl Plugin {
    pub fn issues_text(&self) -> String {
        self.issues.iter().map(Issue::text).collect::<Vec<_>>().join("; ")
    }
}

/// A file in the plugin folder that is not a plugin.
#[derive(Debug, Clone, Serialize)]
pub struct ExtraFile {
    pub path: PathBuf,
    pub reason: &'static str,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Scan {
    pub roots: Vec<PathBuf>,
    pub plugins: Vec<Plugin>,
    pub extra_files: Vec<ExtraFile>,
    /// Folders that could not be opened: the list may be incomplete.
    pub errors: Vec<String>,
}
