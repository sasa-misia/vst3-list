//! Preview of a restore: what would be created and what would be left alone.
use crate::backup_page::list;
use crate::{Request, theme};
use eframe::egui;
use std::path::PathBuf;
use vst3_list::files::human_size;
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
        theme::weak(
            ui,
            "Files already on this computer are never replaced. Restore only backups made by you: plugins are programs.",
        );
        theme::card(ui, |ui| {
            ui.label(format!("{} files to create, {}", plan.create.len(), human_size(plan.size())));
            ui.label(format!("{} files already there", plan.already_there));
            ui.label(format!("{} registry values", plan.registry.len()));
            let different: Vec<String> =
                plan.different.iter().map(|path| path.display().to_string()).collect();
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
    let done = format!("{} files and {} registry values created.", report.files, report.registry_values);
    if report.errors.is_empty() {
        return Ok(format!("{done} Sign in to your plugins again where they ask."));
    }
    let first: Vec<&str> = report.errors.iter().take(ERRORS_SHOWN).map(String::as_str).collect();
    Err(format!("{done} {} errors, starting with:\n{}", report.errors.len(), first.join("\n")))
}
