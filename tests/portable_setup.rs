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
use vst3_list::registry::{self, Data, Entry};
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
        let plan = restore::plan(restore::load(package).unwrap(), &self.places, None).unwrap();
        restore::run(plan, package, &control(&AtomicBool::new(false)))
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
    let plan = restore::plan(restore::load(package.path()).unwrap(), &new.places, None).unwrap();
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
    let plan = restore::plan(restore::load(package.path()).unwrap(), &new.places, None).unwrap();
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

#[test]
fn a_second_backup_adds_to_the_first() {
    let (old, new, package) = (furnished(), Computer::new(), tempfile::tempdir().unwrap());
    old.plugin("Plugins/Other/Bass.vst3", "Bass", "Other", "Instrument");
    back_up_vendor_only(&old, "Acme", package.path());
    back_up_vendor_only(&old, "Other", package.path());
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
        "MICROS~1/Windows/Start Menu/Programs/Startup/x.bat",
    ] {
        fs::write(&path, original.replace("Acme Audio/Presets/lead.xml", hostile)).unwrap();
        let plan = restore::plan(restore::load(package.path()).unwrap(), &new.places, None).unwrap();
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

/// Windows has such links, with names in the language of the user: `ProgramData\\Start Menu`.
#[cfg(unix)]
#[test]
fn a_link_does_not_open_a_folder_of_the_system() {
    use std::os::unix::fs::symlink;
    let (old, new, package) = (furnished(), Computer::new(), tempfile::tempdir().unwrap());
    old.back_up(package.path());
    fs::create_dir_all(new.path("Data/Microsoft/Startup")).unwrap();
    for target in ["Data/Microsoft/Startup", "Data"] {
        let link = new.path("Data/Acme Audio");
        symlink(new.path(target), &link).unwrap();
        let report = new.restore(package.path());
        assert!(
            report.errors.iter().any(|text| text.contains("folder of the system")),
            "{:?}",
            report.errors
        );
        assert!(!new.path(target).join("Presets").exists());
        fs::remove_file(link).unwrap();
    }
    // a link of the user to another disk is fine
    fs::create_dir(new.path("Other disk")).unwrap();
    symlink(new.path("Other disk"), new.path("Data/Acme Audio")).unwrap();
    assert!(new.restore(package.path()).errors.is_empty());
    assert!(new.path("Other disk/Presets/lead.xml").is_file());
}

#[cfg(unix)]
#[test]
fn a_restored_program_does_not_run_as_its_owner() {
    use std::os::unix::fs::PermissionsExt;
    let (old, new, package) = (furnished(), Computer::new(), tempfile::tempdir().unwrap());
    old.back_up(package.path());
    let file = "Data/Acme Audio/Presets/lead.xml";
    fs::set_permissions(package.path().join("files").join(file), fs::Permissions::from_mode(0o4755)).unwrap();
    assert!(new.restore(package.path()).errors.is_empty());
    assert_eq!(fs::metadata(new.path(file)).unwrap().permissions().mode() & 0o7777, 0o755);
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

/// Backs up the plugins with these names, and these sample libraries.
fn back_up_only(computer: &Computer, plugins: &[&str], libraries: &[PathBuf], package: &Path) -> Manifest {
    let inventory = dependencies::inventory(&computer.scan(), &computer.places);
    let chosen: Vec<Vec<bool>> = inventory
        .vendors
        .iter()
        .map(|vendor| vendor.plugins.iter().map(|name| plugins.contains(&name.as_str())).collect())
        .collect();
    let vendors = inventory.only(&chosen);
    let places = computer.places.clone().with_libraries(libraries).unwrap();
    let plan = backup::plan(&vendors.iter().collect::<Vec<_>>(), &places, false);
    backup::run(plan, package, &control(&AtomicBool::new(false))).unwrap()
}

#[test]
fn one_plugin_goes_without_the_others_of_its_folder() {
    let (old, new, package) = (furnished(), Computer::new(), tempfile::tempdir().unwrap());
    old.write("Plugins/Acme/shared.dat", "needed by both");
    back_up_only(&old, &["Synth"], &[], package.path());
    assert!(new.restore(package.path()).errors.is_empty());
    let names: Vec<String> = new.scan().plugins.into_iter().map(|plugin| plugin.name).collect();
    assert_eq!(names, ["Synth"]);
    // what is next to it and the data of the vendor come along
    assert!(new.path("Plugins/Acme/shared.dat").is_file());
    assert!(new.path("Data/Acme Audio/Presets/lead.xml").is_file());
}

#[test]
fn a_sample_library_goes_where_the_user_wants() {
    let (old, new, package) = (furnished(), Computer::new(), tempfile::tempdir().unwrap());
    old.write("Other disk/Strings/a/note.wav", "sound");
    let library = [old.path("Other disk/Strings")];
    let manifest = back_up_only(&old, &["Synth"], &library, package.path());
    assert_eq!(manifest.libraries[0].name, "Strings");

    // without a folder for it, it is told and not put somewhere
    let plan = restore::plan(restore::load(package.path()).unwrap(), &new.places, None).unwrap();
    assert_eq!(plan.libraries, ["Strings"]);
    assert!(plan.refused.iter().any(|text| text.contains("sample library")), "{:?}", plan.refused);

    let plan =
        restore::plan(restore::load(package.path()).unwrap(), &new.places, Some(&new.path("My samples")))
            .unwrap();
    assert!(plan.refused.is_empty(), "{:?}", plan.refused);
    assert!(plan.destinations.contains(&new.path("My samples").join("Strings").display().to_string()));
    let report = restore::run(plan, package.path(), &control(&AtomicBool::new(false)));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(fs::read_to_string(new.path("My samples/Strings/a/note.wav")).unwrap(), "sound");
}

#[test]
fn an_edited_backup_cannot_put_a_library_outside_the_chosen_folder() {
    let (old, new, package) = (furnished(), Computer::new(), tempfile::tempdir().unwrap());
    old.write("Strings/note.wav", "sound");
    back_up_only(&old, &["Synth"], &[old.path("Strings")], package.path());
    let path = package.path().join(backup::MANIFEST_NAME);
    let original = fs::read_to_string(&path).unwrap();
    for hostile in ["..", "../..", "/etc", "a/b", "Microsoft"] {
        let edited = original
            .replace("Libraries/Strings", &format!("Libraries/{hostile}"))
            .replace("\"name\": \"Strings\"", &format!("\"name\": \"{hostile}\""));
        assert_ne!(edited, original);
        fs::write(&path, edited).unwrap();
        let plan =
            restore::plan(restore::load(package.path()).unwrap(), &new.places, Some(&new.path("My samples")))
                .unwrap();
        assert_eq!(plan.refused.len(), 1, "{hostile}: {:?}", plan.create);
    }
}

#[test]
fn two_libraries_with_the_same_name_are_not_mixed_in_a_backup() {
    let (old, package) = (furnished(), tempfile::tempdir().unwrap());
    old.write("a/Samples/x.wav", "a");
    old.write("b/Samples/x.wav", "b");
    back_up_only(&old, &["Synth"], &[old.path("a/Samples")], package.path());
    let places = old.places.clone().with_libraries(&[old.path("b/Samples")]).unwrap();
    let plan = backup::plan(&[], &places, false);
    let error = backup::run(plan, package.path(), &control(&AtomicBool::new(false))).unwrap_err();
    assert!(error.to_string().contains("another library named Samples"), "{error}");
    // the same one again only continues
    assert_eq!(back_up_only(&old, &["Synth"], &[old.path("a/Samples")], package.path()).libraries.len(), 1);
}

#[test]
fn a_backup_never_goes_inside_a_library() {
    let old = furnished();
    old.write("Samples/x.wav", "x");
    let places = old.places.clone().with_libraries(&[old.path("Samples")]).unwrap();
    let plan = backup::plan(&[], &places, false);
    let package = old.path("Samples/backup/not yet there");
    assert!(backup::run(plan, &package, &control(&AtomicBool::new(false))).is_err());
    assert!(!package.exists());
}

#[test]
fn the_registry_follows_a_library_whichever_backup_had_it() {
    let (old, new) = (furnished(), Computer::new());
    old.write("NI/Harp/x.wav", "x");
    let library = [old.path("NI")];
    let harp = old.path("NI/Harp").display().to_string();
    let note = format!("{harp}: used by Acme, add it as a sample library, or copy it yourself");
    for order in [[&library[..], &[]], [&[], &library[..]]] {
        let package = tempfile::tempdir().unwrap();
        for libraries in order {
            let places = old.places.clone().with_libraries(libraries).unwrap();
            let mut plan = backup::plan(&[], &places, false);
            // as read on Windows, where there is a registry
            let (hive, key, name) = ("HKLM".into(), r"SOFTWARE\Acme\Harp".into(), "ContentDir".into());
            plan.registry.push(Entry { hive, key, name, data: registry::to_data(harp.clone(), &places) });
            if libraries.is_empty() {
                plan.not_copied.push(note.clone());
            }
            backup::run(plan, package.path(), &control(&AtomicBool::new(false))).unwrap();
        }
        let manifest = restore::load(package.path()).unwrap();
        assert!(manifest.not_copied.is_empty(), "{:?}", manifest.not_copied);
        let Data::Path { path, .. } = &manifest.registry[0].data else { panic!("{:?}", manifest.registry) };
        let places = new.places.clone().with_libraries_in(&["NI".into()], &new.path("Big")).unwrap();
        assert_eq!(places.to_local(path), Some(new.path("Big/NI/Harp")));
        // until the folder is chosen, a value that leads nowhere is not written
        let plan = restore::plan(manifest, &new.places, None).unwrap();
        assert!(plan.registry.is_empty());
        assert!(plan.refused.iter().any(|text| text.starts_with("Registry values")), "{:?}", plan.refused);
    }
}

#[test]
fn plugins_of_another_vendor_in_the_same_folder_are_told() {
    let (computer, package) = (furnished(), tempfile::tempdir().unwrap());
    computer.plugin("Plugins/Acme/Guest.vst3", "Guest", "Other", "Fx");
    let manifest = back_up_vendor_only(&computer, "Acme", package.path());
    assert!(manifest.files.iter().all(|file| !file.path.relative.contains("Guest")));
    let told =
        manifest.not_copied.iter().filter(|text| text.contains("Guest") && text.contains("not chosen"));
    assert_eq!(told.count(), 1, "{:?}", manifest.not_copied);
}

fn back_up_vendor_only(computer: &Computer, vendor: &str, package: &Path) -> Manifest {
    let inventory = dependencies::inventory(&computer.scan(), &computer.places);
    let chosen = inventory.only(&inventory.choose(&[vendor.into()], &[]).unwrap());
    let plan = backup::plan(&chosen.iter().collect::<Vec<_>>(), &computer.places, false);
    backup::run(plan, package, &control(&AtomicBool::new(false))).unwrap()
}

#[test]
fn vendors_and_plugins_are_chosen_by_name() {
    let computer = furnished();
    computer.plugin("Plugins/Other/Synth.vst3", "Synth", "Other", "Instrument");
    let inventory = dependencies::inventory(&computer.scan(), &computer.places);
    let count = |vendors: &[&str], plugins: &[&str]| {
        let [vendors, plugins] =
            [vendors, plugins].map(|names| names.iter().map(|n| n.to_string()).collect());
        let (vendors, plugins): (Vec<String>, Vec<String>) = (vendors, plugins);
        let chosen = inventory.choose(&vendors, &plugins);
        chosen.map(|chosen| chosen.iter().flatten().filter(|chosen| **chosen).count()).ok()
    };
    assert_eq!(count(&[], &[]), Some(3));
    assert_eq!(count(&["Acme"], &[]), Some(2));
    assert_eq!(count(&[], &["synth"]), Some(2));
    assert_eq!(count(&["Acme"], &["Synth"]), Some(1));
    assert_eq!(count(&["Nobody"], &[]), None);
    assert_eq!(count(&["Other"], &["Echo"]), None);
}
