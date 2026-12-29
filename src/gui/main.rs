//! Window of vst3-list: the list of plugins, with search, and backup and restore on request.
#![cfg_attr(windows, windows_subsystem = "windows")]
mod backup_page;
mod job;
mod list_page;
mod restore_page;
mod theme;

use backup_page::BackupPage;
use eframe::egui;
use job::Job;
use list_page::ListPage;
use restore_page::RestorePage;
use std::path::PathBuf;
use std::sync::Arc;
use vst3_list::dependencies::{self, Inventory};
use vst3_list::export::{self, OutputFormat};
use vst3_list::model::Scan;
use vst3_list::places::{self, Places};
use vst3_list::{backup, restore, scan};

const TITLE: &str = "VST plugins";
const WINDOW_SIZE: [f32; 2] = [1100.0, 740.0];
const MIN_WINDOW_SIZE: [f32; 2] = [720.0, 480.0];
const MARGIN: i8 = 24;
/// macOS shows the icon large in the Dock; the others show it small, where few wide strokes are clearer.
const ICON: &[u8] = if cfg!(target_os = "macos") {
    include_bytes!("../../assets/vst3-list.png")
} else {
    include_bytes!("../../assets/vst3-list_mid.png")
};
/// The same drawing with a wavy edge, for the page only: the icon of a program has a clean one.
const PICTURE: &[u8] = include_bytes!("../../assets/vst3-list_hand.png");
const PICTURE_SIDE: f32 = 36.0;

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(ICON).expect("the icon inside the program is a valid PNG");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_icon(icon)
            .with_inner_size(WINDOW_SIZE)
            .with_min_inner_size(MIN_WINDOW_SIZE),
        ..Default::default()
    };
    // folders given as arguments replace the standard ones
    let folders: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    eframe::run_native(
        TITLE,
        options,
        Box::new(|creation| {
            theme::apply(&creation.egui_ctx);
            let drawing = eframe::icon_data::from_png_bytes(PICTURE)?;
            let picture = theme::picture(&creation.egui_ctx, "drawing", &drawing);
            Ok(Box::new(App::new(&creation.egui_ctx, picture, places::plugin_folders(folders))))
        }),
    )
}

/// Title of the pages without a list, with the drawing.
fn title(ui: &mut egui::Ui, picture: &egui::TextureHandle) {
    theme::show_picture(ui, picture, PICTURE_SIDE);
    ui.heading(TITLE);
}

/// What a finished operation brings back.
pub enum Done {
    Scanned(anyhow::Result<Scan>),
    Inventoried(Inventory),
    BackedUp(anyhow::Result<backup::Manifest>, PathBuf),
    RestorePlanned(anyhow::Result<restore::Plan>, PathBuf),
    Restored(restore::Report),
}

/// Made by the thread that copies: measuring a big library takes long.
type MakePlan = Box<dyn FnOnce(&Places) -> anyhow::Result<backup::Plan> + Send>;

/// What a page asks the window to do.
pub enum Request {
    ShowList,
    Look(Vec<PathBuf>),
    LookAgain,
    Save(OutputFormat),
    Inventory,
    BackUp { to: PathBuf, plan: MakePlan },
    PlanRestore { from: PathBuf, libraries_to: Option<PathBuf> },
    Restore(restore::Plan, PathBuf),
}

enum Page {
    List,
    Backup(BackupPage),
    Restore(RestorePage),
}

struct App {
    picture: egui::TextureHandle,
    /// The last ones asked for, also when they could not be read.
    folders: Vec<PathBuf>,
    places: Arc<Places>,
    scan: Arc<Scan>,
    list: ListPage,
    page: Page,
    job: Option<Job<Done>>,
    /// Result of the last operation, good or bad.
    message: Option<Result<String, String>>,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.collect_result();
        let frame = egui::Frame::central_panel(ui.style()).inner_margin(MARGIN);
        let request = egui::CentralPanel::default().frame(frame).show(ui, |ui| self.contents(ui)).inner;
        if let Some(request) = request {
            self.handle(&ctx, request);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(job) = &self.job {
            job.stop();
        }
    }
}

impl App {
    fn new(ctx: &egui::Context, picture: egui::TextureHandle, folders: Vec<PathBuf>) -> Self {
        let mut app = Self {
            picture,
            folders: Vec::new(),
            places: Arc::new(Places::detect(&folders)),
            scan: Arc::default(),
            list: ListPage::default(),
            page: Page::List,
            job: None,
            message: None,
        };
        app.look(ctx, folders);
        app
    }

    fn contents(&mut self, ui: &mut egui::Ui) -> Option<Request> {
        if let Some(job) = &self.job {
            ui.horizontal(|ui| title(ui, &self.picture));
            theme::separator(ui);
            theme::card(ui, |ui| job.show(ui));
            return None;
        }
        let mut close = false;
        if let Some(message) = &self.message {
            theme::card(ui, |ui| {
                match message {
                    Ok(text) => _ = ui.label(text),
                    Err(text) => theme::error(ui, text),
                }
                close = ui.button("Close").clicked();
            });
        }
        if close {
            self.message = None;
        }
        match &mut self.page {
            Page::List => self.list.show(ui, &self.scan, &self.picture),
            Page::Backup(page) => page.show(ui),
            Page::Restore(page) => page.show(ui),
        }
    }

    fn look(&mut self, ctx: &egui::Context, folders: Vec<PathBuf>) {
        self.places = Arc::new(Places::detect(&folders));
        self.folders.clone_from(&folders);
        self.job = Some(Job::start(ctx, "Reading the plugins…", false, move |_, step| {
            let step = |done, total| step(done as u64, total as u64);
            Done::Scanned(scan::scan(&folders, &scan::Progress { step: &step }))
        }));
    }

    fn handle(&mut self, ctx: &egui::Context, request: Request) {
        self.message = None;
        let places = self.places.clone();
        match request {
            Request::ShowList => self.page = Page::List,
            Request::Look(folders) => self.look(ctx, folders),
            Request::LookAgain => self.look(ctx, self.folders.clone()),
            Request::Save(format) => self.save(format),
            Request::Inventory => {
                let scan = self.scan.clone();
                self.job =
                    Some(Job::start(ctx, "Looking for the data of each plugin…", false, move |_, _| {
                        Done::Inventoried(dependencies::inventory(&scan, &places))
                    }));
            }
            Request::BackUp { to, plan } => {
                self.job = Some(Job::start(ctx, "Copying and checking…", true, move |cancelled, step| {
                    let control = backup::Control { cancelled, step };
                    Done::BackedUp(plan(&places).and_then(|plan| backup::run(plan, &to, &control)), to)
                }));
            }
            Request::PlanRestore { from, libraries_to } => {
                self.job = Some(Job::start(ctx, "Reading the backup…", false, move |_, _| {
                    Done::RestorePlanned(
                        restore::load(&from)
                            .and_then(|manifest| restore::plan(manifest, &places, libraries_to.as_deref())),
                        from,
                    )
                }));
            }
            Request::Restore(plan, from) => {
                self.job = Some(Job::start(ctx, "Copying and checking…", true, move |cancelled, step| {
                    Done::Restored(restore::run(plan, &from, &backup::Control { cancelled, step }))
                }));
            }
        }
    }

    fn save(&mut self, format: OutputFormat) {
        let saved = export::default_folder().and_then(|folder| export::write(&self.scan, &folder, &[format]));
        self.message = Some(match saved {
            Ok(files) => {
                let names: Vec<String> = files.iter().map(|path| path.display().to_string()).collect();
                Ok(format!("Saved: {}", names.join(", ")))
            }
            Err(error) => Err(format!("{error:#}")),
        });
    }

    fn collect_result(&mut self) {
        let Some(result) = self.job.as_ref().and_then(Job::poll) else { return };
        self.job = None;
        let failed = |error: anyhow::Error| Some(Err(format!("{error:#}")));
        match result {
            Ok(Done::Scanned(Ok(scan))) => {
                self.scan = Arc::new(scan);
                self.list = ListPage::default();
                self.page = Page::List;
            }
            Ok(Done::Inventoried(inventory)) => self.page = Page::Backup(BackupPage::new(inventory)),
            Ok(Done::BackedUp(Ok(manifest), to)) => {
                self.page = Page::List;
                self.message = Some(backup_page::result(&manifest, &to));
            }
            Ok(Done::RestorePlanned(Ok(plan), from)) => {
                self.page = Page::Restore(RestorePage::new(plan, from))
            }
            Ok(Done::Restored(report)) => {
                self.page = Page::List;
                self.message = Some(restore_page::result(&report));
            }
            Ok(
                Done::Scanned(Err(error))
                | Done::BackedUp(Err(error), _)
                | Done::RestorePlanned(Err(error), _),
            ) => self.message = failed(error),
            Err(error) => self.message = Some(Err(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ICON, PICTURE};

    #[test]
    fn the_drawings_can_be_read() {
        for drawing in [ICON, PICTURE] {
            let drawing = eframe::icon_data::from_png_bytes(drawing).unwrap();
            assert_eq!(drawing.width, drawing.height);
        }
    }
}
