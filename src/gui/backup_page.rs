//! Choice of what to back up: one row per vendor, with what was found outside the plugin folder.
use crate::{Request, theme};
use eframe::egui;
use std::path::Path;
use vst3_list::backup::{self, Manifest};
use vst3_list::dependencies::{Inventory, Vendor};
use vst3_list::files::{counted, human_size};

pub struct BackupPage {
    inventory: Inventory,
    chosen: Vec<bool>,
    include_possible: bool,
}

impl BackupPage {
    pub fn new(inventory: Inventory) -> Self {
        Self { chosen: vec![true; inventory.vendors.len()], inventory, include_possible: false }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Request> {
        let mut request = None;
        ui.heading("Back up plugins");
        theme::separator(ui);
        theme::weak(
            ui,
            "Copies the plugins with their folders and registry keys. Licences are not transferred: \
             you will sign in again on the new computer.",
        );
        ui.horizontal(|ui| {
            if ui.button("Back").clicked() {
                request = Some(Request::ShowList);
            }
            if ui.button("All").clicked() {
                self.chosen.fill(true);
            }
            if ui.button("None").clicked() {
                self.chosen.fill(false);
            }
            ui.checkbox(&mut self.include_possible, "Include the folders that only look related")
                .on_hover_text(
                    "They have a name similar to the vendor or to a plugin: check them in the list",
                );
        });
        let count = self.chosen.iter().filter(|chosen| **chosen).count();
        ui.horizontal(|ui| {
            if theme::primary(ui, count > 0, "Choose where and start") {
                let dialog = rfd::FileDialog::new().set_title("Empty folder for the backup");
                request = dialog.pick_folder().map(|to| self.back_up(to));
            }
            let size: u64 = self.vendors().map(|vendor| self.size(vendor)).sum();
            theme::weak(
                ui,
                format!("{}, {} of data plus the plugins", counted(count, "vendor"), human_size(size)),
            );
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (vendor, chosen) in self.inventory.vendors.iter().zip(&mut self.chosen) {
                row(ui, vendor, chosen);
            }
            list(ui, "Programs that manage licences, to install again", &self.inventory.licence_managers);
            list(ui, "Not readable", &self.inventory.errors);
        });
        request
    }

    fn vendors(&self) -> impl Iterator<Item = &Vendor> {
        self.inventory
            .vendors
            .iter()
            .zip(&self.chosen)
            .filter(|(_, chosen)| **chosen)
            .map(|(vendor, _)| vendor)
    }

    fn size(&self, vendor: &Vendor) -> u64 {
        let folders = vendor.folders.iter().filter(|folder| folder.certain || self.include_possible);
        folders.map(|folder| folder.size).sum()
    }

    fn back_up(&self, to: std::path::PathBuf) -> Request {
        let vendors: Vec<Vendor> = self.vendors().cloned().collect();
        let include_possible = self.include_possible;
        let errors = self.inventory.errors.clone();
        let plan = move |places: &_| {
            let mut plan = backup::plan(&vendors.iter().collect::<Vec<_>>(), places, include_possible);
            plan.not_copied.extend(errors.iter().map(|error| format!("Not readable: {error}")));
            plan
        };
        Request::BackUp { to, plan: Box::new(plan) }
    }
}

fn row(ui: &mut egui::Ui, vendor: &Vendor, chosen: &mut bool) {
    ui.horizontal_top(|ui| {
        ui.checkbox(chosen, "");
        let plugins = counted(vendor.plugins.len(), "plugin");
        let title = format!("{}   {plugins}, {}", vendor.name, human_size(vendor.data_size()));
        ui.collapsing(title, |ui| {
            theme::weak(ui, vendor.plugins.join(", "));
            for folder in &vendor.folders {
                let doubt = if folder.certain { "" } else { "   (only looks related)" };
                ui.label(format!("{}   {}{doubt}", folder.path.display(), human_size(folder.size)));
            }
            for (hive, key) in &vendor.registry_keys {
                ui.label(format!("Registry: {hive}\\{key}"));
            }
            for path in &vendor.external_content {
                ui.label(format!("{}   (elsewhere: copy it yourself)", path.display()));
            }
        });
    });
}

pub fn list(ui: &mut egui::Ui, title: &str, lines: &[String]) {
    if !lines.is_empty() {
        ui.collapsing(format!("{title} ({})", lines.len()), |ui| {
            lines.iter().for_each(|line| {
                ui.label(line);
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
