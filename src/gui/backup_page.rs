//! Choice of what to back up: one row per vendor, with what was found outside the plugin folder.
use crate::{Request, theme};
use eframe::egui;
use std::path::{Path, PathBuf};
use vst3_list::backup::{self, BEFORE_MOVING, EXPERIMENTAL, Manifest};
use vst3_list::dependencies::{Inventory, Vendor};
use vst3_list::files::{counted, human_size, printable};
use vst3_list::places::Places;

pub struct BackupPage {
    inventory: Inventory,
    /// For each vendor, which of its plugins.
    chosen: Vec<Vec<bool>>,
    include_possible: bool,
    libraries: Vec<PathBuf>,
}

impl BackupPage {
    pub fn new(inventory: Inventory) -> Self {
        let chosen = inventory.vendors.iter().map(|vendor| vec![true; vendor.plugins.len()]).collect();
        Self { chosen, inventory, include_possible: false, libraries: Vec::new() }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Request> {
        let mut request = None;
        ui.heading("Back up plugins");
        theme::separator(ui);
        theme::weak(ui, EXPERIMENTAL);
        theme::weak(
            ui,
            "Copies the plugins with their folders and registry keys. Licences are not transferred: \
             you will sign in again on the new computer.",
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("Back").clicked() {
                request = Some(Request::ShowList);
            }
            if ui.button("All").clicked() {
                self.choose_all(true);
            }
            if ui.button("None").clicked() {
                self.choose_all(false);
            }
            if ui
                .button("Add a sample library…")
                .on_hover_text(
                    "A folder of samples on any disk. On the new computer you choose where it goes",
                )
                .clicked()
            {
                let dialog = rfd::FileDialog::new().set_title("Folder of the sample library");
                self.libraries.extend(dialog.pick_folder());
            }
            ui.checkbox(&mut self.include_possible, "Include the folders that only look related")
                .on_hover_text(
                    "They have a name similar to the vendor or to a plugin: check them in the list",
                );
        });
        self.show_libraries(ui);
        let plugins = self.chosen.iter().flatten().filter(|chosen| **chosen).count();
        ui.horizontal(|ui| {
            if theme::primary(ui, plugins > 0, "Choose where and start") {
                let dialog = rfd::FileDialog::new().set_title("Empty folder for the backup");
                request = dialog.pick_folder().map(|to| self.back_up(to));
            }
            let chosen: Vec<&Vendor> = self.vendors().collect();
            let size: u64 = chosen.iter().map(|vendor| self.size(vendor)).sum();
            let (plugins, vendors) = (counted(plugins, "plugin"), counted(chosen.len(), "vendor"));
            let libraries =
                if self.libraries.is_empty() { "" } else { " and the libraries, not measured yet" };
            theme::weak(
                ui,
                format!(
                    "{plugins} of {vendors}, {} of data besides the plugins{libraries}",
                    human_size(size)
                ),
            );
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            // first, or nobody would see them below hundreds of vendors
            list(ui, "Programs that manage licences, to install again", &self.inventory.licence_managers);
            list(ui, BEFORE_MOVING, &self.inventory.before_moving);
            for (vendor, chosen) in self.inventory.vendors.iter().zip(&mut self.chosen) {
                row(ui, vendor, chosen, &self.libraries);
            }
            list(ui, "Not readable", &self.inventory.errors);
        });
        request
    }

    fn choose_all(&mut self, chosen: bool) {
        self.chosen.iter_mut().for_each(|plugins| plugins.fill(chosen));
    }

    fn show_libraries(&mut self, ui: &mut egui::Ui) {
        self.libraries.retain(|library| {
            ui.horizontal(|ui| {
                let keep = !ui.button("Remove").clicked();
                ui.label(format!("Sample library: {}", library.display()));
                keep
            })
            .inner
        });
    }

    fn vendors(&self) -> impl Iterator<Item = &Vendor> {
        let vendors = self.inventory.vendors.iter().zip(&self.chosen);
        vendors.filter(|(_, chosen)| chosen.contains(&true)).map(|(vendor, _)| vendor)
    }

    fn size(&self, vendor: &Vendor) -> u64 {
        let folders = vendor.folders.iter().filter(|folder| folder.certain || self.include_possible);
        folders.map(|folder| folder.size).sum()
    }

    fn back_up(&self, to: PathBuf) -> Request {
        let vendors = self.inventory.only(&self.chosen);
        let (include_possible, libraries) = (self.include_possible, self.libraries.clone());
        let errors = self.inventory.errors.clone();
        let plan = move |places: &Places| {
            let places = places.clone().with_libraries(&libraries)?;
            let mut plan = backup::plan(&vendors.iter().collect::<Vec<_>>(), &places, include_possible);
            plan.not_copied.extend(errors.iter().map(|error| format!("Not readable: {error}")));
            Ok(plan)
        };
        Request::BackUp { to, plan: Box::new(plan) }
    }
}

fn row(ui: &mut egui::Ui, vendor: &Vendor, chosen: &mut [bool], libraries: &[PathBuf]) {
    ui.horizontal_top(|ui| {
        let mut all = !chosen.contains(&false);
        let only_some = !all && chosen.contains(&true);
        if ui.add(egui::Checkbox::without_text(&mut all).indeterminate(only_some)).changed() {
            chosen.fill(all);
        }
        let plugins = counted(vendor.plugins.len(), "plugin");
        let title = format!("{}   {plugins}, {}", vendor.name, human_size(vendor.data_size()));
        ui.collapsing(title, |ui| {
            ui.horizontal_wrapped(|ui| {
                for ((plugin, path), chosen) in vendor.plugins.iter().zip(&vendor.own_paths).zip(chosen) {
                    // two editions of a plugin have the same name
                    ui.checkbox(chosen, plugin).on_hover_text(path.display().to_string());
                }
            });
            for folder in &vendor.folders {
                let doubt = if folder.certain { "" } else { "   (only looks related)" };
                ui.label(format!("{}   {}{doubt}", folder.path.display(), human_size(folder.size)));
            }
            for (hive, key) in &vendor.registry_keys {
                ui.label(format!("Registry: {hive}\\{key}"));
            }
            for path in &vendor.external_content {
                let added = libraries.iter().any(|library| path.starts_with(library));
                let what =
                    if added { "in a sample library" } else { "elsewhere: add it as a sample library" };
                ui.label(format!("{}   ({what})", path.display()));
            }
        });
    });
}

pub fn list(ui: &mut egui::Ui, title: &str, lines: &[String]) {
    if !lines.is_empty() {
        ui.collapsing(format!("{title} ({})", lines.len()), |ui| {
            lines.iter().for_each(|line| {
                ui.label(printable(line));
            });
        });
    }
}

pub fn result(manifest: &Manifest, to: &Path) -> Result<String, String> {
    let mut text = format!("{} copied to {}.", counted(manifest.files.len(), "file"), to.display());
    if !manifest.not_copied.is_empty() {
        text += &format!(
            " Left out: {}. The list is in {} under \"not_copied\".",
            manifest.not_copied.len(),
            backup::MANIFEST_NAME
        );
    }
    text += " It may contain account data: keep it private.";
    match manifest.failed {
        0 => Ok(text),
        failed => Err(format!("The backup is not complete: {} not copied. {text}", counted(failed, "file"))),
    }
}
