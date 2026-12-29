//! Tunable values and recognition tables, each with the reason it exists.

/// Files read whole into memory (`moduleinfo.json`, `Info.plist`) are a few kB; more is not metadata.
pub const MAX_TEXT_METADATA_BYTES: u64 = 4 * 1024 * 1024;

/// Limits for damaged or hostile files, far above anything real: levels of brackets in `moduleinfo.json`,
/// values in `Info.plist`, length of a name in a Windows library, bytes of all the library names it needs.
pub const MAX_JSON_DEPTH: usize = 64;
pub const MAX_PLIST_EVENTS: usize = 100_000;
pub const MAX_PE_NAME_BYTES: usize = 512;
pub const MAX_PE_IMPORT_BYTES: usize = 1 << 20;

/// Longest text that Excel accepts in a cell is 32767 characters.
pub const MAX_CELL_CHARACTERS: usize = 32_000;

/// Beginning of a name or version that decides its place in the list: real ones are far shorter, and a
/// damaged file may declare millions of characters.
pub const MAX_SORTED_CHARACTERS: usize = 200;

/// Shortest name compared by "contains": shorter ones ("SSL", "Air") match by accident.
pub const MIN_FUZZY_NAME_LENGTH: usize = 5;

/// A backup needs this much free space beyond its own size, so the disk is never filled.
pub const BACKUP_SPACE_MARGIN_BYTES: u64 = 512 * 1024 * 1024;

/// Sampler engines that sign many different products with their own name (seen in real VST3 folders,
/// December 2026): the name and vendor in the metadata are the engine's, not the plugin's.
pub const ENGINES: &[&str] = &["Maize Sampler", "Maizesoft", "Romplur"];

/// Values left by project templates, which say nothing about the author.
pub const PLACEHOLDER_VENDORS: &[&str] =
    &["yourcompany", "mycompany", "companyname", "manufacturer", "vendor", "unknown"];

/// Legal forms removed before comparing two vendor names.
pub const LEGAL_SUFFIXES: &[&str] =
    &["gmbh", "inc", "llc", "ltd", "limited", "srl", "sas", "ab", "bv", "oy", "corp", "corporation", "co"];

/// Folders and registry keys of the system and of common programs, never taken for a vendor: neither read
/// in a backup nor written by a restore. The second part holds what starts programs by itself. Names
/// starting with "Microsoft" or "Windows" are refused too (`names::is_system`).
pub const SYSTEM_FOLDERS: &[&str] = &[
    "commonfiles",
    "packages",
    "temp",
    "programs",
    "vst3",
    "vstplugins",
    "google",
    "apple",
    "intel",
    "nvidia",
    "amd",
    "adobe",
    "autostart",
    "systemd",
    "ssh",
    "openssh",
    "gnupg",
    "config",
    "local",
    "bin",
    "bashrcd",
    "profiled",
    "environmentd",
    "fish",
    "dbus1",
    "applications",
    "launchagents",
    "powershell",
    "khronos",
    "odbc",
    "classes",
    "clients",
    "policies",
    "registeredapplications",
    "wow6432node",
];

/// Applications that hold the licences: they are installed again, never copied.
/// (name shown, text looked for among the installed programs)
pub const LICENCE_MANAGERS: &[(&str, &str)] = &[
    ("iLok License Manager", "ilok license manager"),
    ("Native Access", "native access"),
    ("Arturia Software Center", "arturia software center"),
    ("Waves Central", "waves central"),
    ("IK Product Manager", "ik product manager"),
    ("Plugin Alliance Installation Manager", "plugin alliance installation manager"),
    ("Steinberg Activation Manager", "steinberg activation manager"),
    ("eLicenser Control Center", "elicenser"),
    ("CodeMeter Runtime", "codemeter"),
    ("Softube Central", "softube central"),
    ("Spitfire Audio", "spitfire audio"),
    ("Splice", "splice"),
];

/// Libraries of the Microsoft Visual C++ runtime, installed by its redistributable package.
pub const VC_RUNTIME_PREFIXES: &[&str] = &["msvcp", "vcruntime", "msvcr", "concrt", "vcomp", "mfc"];
