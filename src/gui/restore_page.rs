//! Preview of a restore: what would be created and what would be left alone.
use crate::backup_page::list;
use crate::{Request, theme};
use eframe::egui;
use std::path::PathBuf;
use vst3_list::backup::EXPERIMENTAL;
use vst3_list::files::{counted, human_size};
use vst3_list::restore::{Plan, Report};

const ERRORS_SHOWN: usize = 5;

pub struct RestorePage {
    plan: Option<Plan>,
    from: PathBuf,
}

impl RestorePage {
    pub fn new(plan: Plan, from: PathBuf) -> Self {
        Self { plan: Some(plan), from }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Request> {
        let plan = self.plan.take()?;
        ui.heading("Restore a backup");
        theme::separator(ui);
        theme::weak(ui, EXPERIMENTAL);
        theme::weak(
            ui,
            "Files already on this computer are never replaced. Restore only backups made by you: plugins are programs.",
        );
        theme::card(ui, |ui| {
            ui.label(format!(
                "{} to create, {}",
                counted(plan.create.len(), "file"),
                human_size(plan.size())
            ));
            ui.label(format!("{} already there", counted(plan.already_there, "file")));
            ui.label(counted(plan.registry.len(), "registry value"));
            let different: Vec<String> =
                plan.different.iter().map(|path| path.display().to_string()).collect();
            list(ui, "Sample libraries in this backup", &plan.libraries);
            list(ui, "Different on this computer, kept", &different);
            let destinations: Vec<String> = plan.destinations.iter().cloned().collect();
            list(ui, "Folders and registry keys to write", &destinations);
            list(ui, "Cannot be restored", &plan.refused);
        });
        if cfg!(windows) {
            theme::weak(ui, "System folders can be written only if you start this program as administrator.");
        }
        let mut request = None;
        ui.horizontal(|ui| {
            if ui.button("Back").clicked() {
                request = Some(Request::ShowList);
            }
            if !plan.libraries.is_empty()
                && ui
                    .button("Choose where the libraries go…")
                    .on_hover_text("Each one gets its own folder inside the one you choose")
                    .clicked()
            {
                let dialog = rfd::FileDialog::new().set_title("Folder for the sample libraries");
                let from = self.from.clone();
                request =
                    dialog.pick_folder().map(|to| Request::PlanRestore { from, libraries_to: Some(to) });
            }
            if theme::primary(ui, !plan.create.is_empty() || !plan.registry.is_empty(), "Restore") {
                request = Some(Request::Restore(Plan::default(), self.from.clone()));
            }
        });
        if let Some(Request::Restore(chosen, _)) = &mut request {
            *chosen = plan;
        } else {
            self.plan = Some(plan);
        }
        request
    }
}

pub fn result(report: &Report) -> Result<String, String> {
    let values = counted(report.registry_values, "registry value");
    let done = format!("{} and {values} created.", counted(report.files, "file"));
    if report.errors.is_empty() {
        return Ok(format!("{done} Sign in to your plugins again where they ask."));
    }
    let first: Vec<&str> = report.errors.iter().take(ERRORS_SHOWN).map(String::as_str).collect();
    let errors = counted(report.errors.len(), "error");
    Err(format!("{done} {errors}, starting with:\n{}", first.join("\n")))
}
