//! From the plugin folders of one computer to those of another, through scan, inventory, backup, restore.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use vst3_list::backup::{self, Control, Manifest};
use vst3_list::dependencies;
use vst3_list::export::{self, OutputFormat};
use vst3_list::model::{Issue, Kind, Scan, Source};
use vst3_list::places::{Place, Places};
use vst3_list::{restore, scan};

/// A folder that plays the part of a whole computer.
struct Computer {
    folder: TempDir,
    places: Places,
}

impl Computer {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let place = |name: &str, holds_plugins| {
            let path = folder.path().join(name);
            fs::create_dir(&path).unwrap();
            Place::new(name, path, holds_plugins)
        };
        let places = Places::new(vec![place("Plugins", true), place("Data", false)]);
        Self { folder, places }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.folder.path().join(relative)
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// A VST3 folder that declares itself as the format asks.
    fn plugin(&self, relative: &str, name: &str, vendor: &str, category: &str) {
        let description = format!(
            r#"{{ "Name": "{name}", "Version": "1.2.3",
                "Factory Info": {{ "Vendor": "{vendor}", "URL": "https://example.com", "E-Mail": "", "Flags": {{}} }},
                "Classes": [ {{ "CID": "00112233445566778899AABBCCDDEEFF", "Category": "Audio Module Class",
                    "Name": "{name}", "Vendor": "{vendor}", "Version": "1.2.3", "Sub Categories": ["{category}"], }}, ], }}"#
        );
        self.write(&format!("{relative}/Contents/Resources/moduleinfo.json"), &description);
    }

    fn scan(&self) -> Scan {
        scan::scan(&[self.path("Plugins")], &scan::Progress { step: &|_, _| {} }).unwrap()
    }

    fn back_up(&self, package: &Path) -> Manifest {
        let inventory = dependencies::inventory(&self.scan(), &self.places);
        let plan = backup::plan(&inventory.vendors.iter().collect::<Vec<_>>(), &self.places, false);
        backup::run(plan, package, &control(&AtomicBool::new(false))).unwrap()
    }

    fn restore(&self, package: &Path) -> restore::Report {
        let plan = restore::plan(restore::load(package).unwrap(), &self.places);
        restore::run(plan, package, &self.places, &control(&AtomicBool::new(false)))
    }
}

fn control(cancelled: &AtomicBool) -> Control<'_> {
    Control { cancelled, step: &|_, _| {} }
}

fn furnished() -> Computer {
    let computer = Computer::new();
    computer.plugin("Plugins/Acme/Synth.vst3", "Synth", "Acme Audio Ltd", "Instrument");
    computer.plugin("Plugins/Acme/Delays/Echo.vst3", "Echo", "Acme Audio", "Fx");
    computer.write("Plugins/Acme/manual.pdf", "manual");
    computer.write("Data/Acme Audio/Presets/lead.xml", "<Preset/>");
    computer.write("Data/Unrelated/file.txt", "private");
    computer
}

#[test]
fn metadata_decides_name_vendor_and_type() {
    let scan = furnished().scan();
    assert_eq!(scan.plugins.len(), 2);
    let synth = scan.plugins.iter().find(|plugin| plugin.name == "Synth").unwrap();
    assert_eq!(synth.kind, Kind::Instrument);
    assert_eq!(synth.vendor_source, Source::ModuleInfo);
    assert_eq!(synth.version.as_deref(), Some("1.2.3"));
    assert_eq!(scan.extra_files.len(), 1);
}

#[test]
fn copies_of_the_same_plugin_are_reported() {
    let computer = furnished();
    computer.plugin("Plugins/Old/Synth.vst3", "Synth", "Acme Audio Ltd", "Instrument");
    let duplicates = |scan: Scan| {
        scan.plugins
            .iter()
            .filter(|p| p.issues.iter().any(|issue| matches!(issue, Issue::Duplicate(_))))
            .count()
    };
    assert_eq!(duplicates(computer.scan()), 2);
}

#[test]
fn a_folder_given_twice_or_inside_another_is_read_once() {
    let computer = furnished();
    let (all, inside) = (computer.path("Plugins"), computer.path("Plugins/Acme"));
    for roots in [vec![all.clone(), all.clone()], vec![all.clone(), inside.clone()], vec![inside, all]] {
        let scan = scan::scan(&roots, &scan::Progress { step: &|_, _| {} }).unwrap();
        assert_eq!((scan.plugins.len(), scan.extra_files.len()), (2, 1), "{roots:?}");
        // the backup copies the whole vendor folder only when it knows it
        assert!(scan.plugins.iter().all(|plugin| plugin.vendor_folder == "Acme"), "{roots:?}");
        let is_copy = |issue: &Issue| matches!(issue, Issue::Duplicate(_));
        assert!(!scan.plugins.iter().any(|plugin| plugin.issues.iter().any(is_copy)), "{roots:?}");
    }
}

#[test]
fn a_wrong_folder_is_told_apart_from_a_missing_one() {
    let computer = furnished();
    let error = |relative: &str| {
        let roots = [computer.path(relative)];
        scan::scan(&roots, &scan::Progress { step: &|_, _| {} }).unwrap_err().to_string()
    };
    assert!(error("Nowhere").starts_with("This folder does not exist"));
    assert!(error("Plugins/Acme/manual.pdf").starts_with("This is a file, not a folder"));
}

#[test]
fn every_format_is_written() {
    let out = tempfile::tempdir().unwrap();
    let formats = [OutputFormat::Xlsx, OutputFormat::Html, OutputFormat::Csv, OutputFormat::Json];
    let files = export::write(&furnished().scan(), out.path(), &formats).unwrap();
    assert_eq!(files.len(), 6);
    assert!(fs::read_to_string(out.path().join("VST3_List.html")).unwrap().contains("<td>Synth</td>"));
    // an empty list is a valid list
    export::write(&Scan::default(), out.path(), &formats).unwrap();
}

#[test]
fn a_backup_arrives_on_another_computer() {
    let (old, new, package) = (furnished(), Computer::new(), tempfile::tempdir().unwrap());
    let manifest = old.back_up(package.path());
    assert_eq!(manifest.files.len(), 4);
    let report = new.restore(package.path());
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(new.scan().plugins.len(), 2);
    assert_eq!(fs::read_to_string(new.path("Data/Acme Audio/Presets/lead.xml")).unwrap(), "<Preset/>");
    assert!(!new.path("Data/Unrelated").exists());
    // a second time there is nothing left to do
    assert_eq!(new.restore(package.path()).files, 0);
}

#[test]
fn a_restore_never_replaces_a_file() {
    let (old, new, package) = (furnished(), Computer::new(), tempfile::tempdir().unwrap());
    old.back_up(package.path());
    new.write("Data/Acme Audio/Presets/lead.xml", "mine");
    let plan = restore::plan(restore::load(package.path()).unwrap(), &new.places);
    assert_eq!(plan.different.len(), 1);
    new.restore(package.path());
    assert_eq!(fs::read_to_string(new.path("Data/Acme Audio/Presets/lead.xml")).unwrap(), "mine");
}

#[test]
fn a_damaged_or_edited_backup_is_refused() {
    let (old, new, package) = (furnished(), Computer::new(), tempfile::tempdir().unwrap());
    old.back_up(package.path());
    fs::write(package.path().join("files/Data/Acme Audio/Presets/lead.xml"), "changed!!").unwrap();
    let report = new.restore(package.path());
    assert_eq!(report.errors.len(), 1);
    assert!(!new.path("Data/Acme Audio/Presets/lead.xml").exists());

    let path = package.path().join(backup::MANIFEST_NAME);
    let text = fs::read_to_string(&path).unwrap().replace("Acme Audio/Presets/lead.xml", "../../outside.xml");
    fs::write(&path, text).unwrap();
    let plan = restore::plan(restore::load(package.path()).unwrap(), &new.places);
    assert_eq!(plan.refused.len(), 1);
}

#[test]
fn a_backup_never_goes_into_a_folder_being_copied() {
    let computer = furnished();
    let inventory = dependencies::inventory(&computer.scan(), &computer.places);
    // the same folder, written in another way
    let package = computer.path("Plugins/../Plugins/Acme");
    let plan = backup::plan(&inventory.vendors.iter().collect::<Vec<_>>(), &computer.places, false);
    let error = backup::run(plan, &package, &control(&AtomicBool::new(false))).unwrap_err();
    assert!(error.to_string().contains("being copied"), "{error}");
    assert!(!package.join(backup::MANIFEST_NAME).exists());
}

/// Backs up one vendor only.
fn back_up_vendor(computer: &Computer, vendor: &str, package: &Path) -> Manifest {
    let inventory = dependencies::inventory(&computer.scan(), &computer.places);
    let chosen: Vec<_> = inventory.vendors.iter().filter(|found| found.name == vendor).collect();
    let plan = backup::plan(&chosen, &computer.places, false);
    backup::run(plan, package, &control(&AtomicBool::new(false))).unwrap()
}

#[test]
fn a_second_backup_adds_to_the_first() {
    let (old, new, package) = (furnished(), Computer::new(), tempfile::tempdir().unwrap());
    old.plugin("Plugins/Other/Bass.vst3", "Bass", "Other", "Instrument");
    back_up_vendor(&old, "Acme", package.path());
    back_up_vendor(&old, "Other", package.path());
    assert!(new.restore(package.path()).errors.is_empty());
    assert_eq!(new.scan().plugins.len(), 3);
}

#[test]
fn files_with_the_name_of_a_temporary_one_are_safe() {
    let (old, new, package) = (furnished(), Computer::new(), tempfile::tempdir().unwrap());
    old.write("Data/Acme Audio/a", "a");
    old.write("Data/Acme Audio/a.part", "other");
    assert_eq!(old.back_up(package.path()).files.len(), 6);
    new.write("Data/Acme Audio/Presets/lead.xml.part", "mine");
    assert!(new.restore(package.path()).errors.is_empty());
    assert_eq!(fs::read_to_string(new.path("Data/Acme Audio/a.part")).unwrap(), "other");
    assert_eq!(fs::read_to_string(new.path("Data/Acme Audio/Presets/lead.xml.part")).unwrap(), "mine");
}

#[test]
fn an_edited_backup_cannot_write_where_programs_start_by_themselves() {
    let (old, new, package) = (furnished(), Computer::new(), tempfile::tempdir().unwrap());
    old.back_up(package.path());
    let path = package.path().join(backup::MANIFEST_NAME);
    let original = fs::read_to_string(&path).unwrap();
    for hostile in [
        "Microsoft/Windows/Start Menu/Programs/Startup/x.bat",
        ".bashrc",
        ".ssh/authorized_keys",
        "autostart/x.desktop",
        "VST3 Presets/x.bat",
    ] {
        fs::write(&path, original.replace("Acme Audio/Presets/lead.xml", hostile)).unwrap();
        let plan = restore::plan(restore::load(package.path()).unwrap(), &new.places);
        assert_eq!(plan.refused.len(), 1, "{hostile}");
        let data = new.path("Data").display().to_string();
        assert!(plan.destinations.iter().all(|folder| !folder.starts_with(&data)), "{hostile}");
        // what is refused is told also at the end
        assert_eq!(new.restore(package.path()).errors.len(), 1);
    }
}

#[test]
fn a_very_long_list_still_becomes_a_workbook() {
    let computer = furnished();
    let names: Vec<String> = (0..1500).map(|index| format!("A plugin with a long name {index}")).collect();
    let mut scan = computer.scan();
    scan.plugins[0].also_contains = names;
    let out = tempfile::tempdir().unwrap();
    assert_eq!(export::write(&scan, out.path(), &[OutputFormat::Xlsx]).unwrap().len(), 1);
}

#[cfg(unix)]
#[test]
fn links_are_neither_replaced_nor_forgotten() {
    use std::os::unix::fs::symlink;
    let (old, new, package) = (furnished(), Computer::new(), tempfile::tempdir().unwrap());
    fs::create_dir(old.path("library")).unwrap();
    symlink(old.path("library"), old.path("Data/Acme")).unwrap();
    let manifest = old.back_up(package.path());
    assert!(
        manifest.not_copied.iter().any(|text| text.contains("copy it yourself")),
        "{:?}",
        manifest.not_copied
    );

    fs::create_dir_all(new.path("Data/Acme Audio/Presets")).unwrap();
    let link = new.path("Data/Acme Audio/Presets/lead.xml");
    symlink("/unplugged/lead.xml", &link).unwrap();
    new.restore(package.path());
    assert!(link.is_symlink());
}
