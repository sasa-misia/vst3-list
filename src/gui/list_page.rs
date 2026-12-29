//! The list of plugins: search, filters, sorting, and the details of the chosen one.
use crate::{Request, theme};
use eframe::egui::{self, RichText, Sense};
use egui_extras::{Column, TableBuilder};
use vst3_list::export::OutputFormat;
use vst3_list::files::human_size;
use vst3_list::model::{Issue, Kind, Plugin, Scan};
use vst3_list::names::sort_key;

const ROW_HEIGHT: f32 = 30.0;
const DETAILS_HEIGHT: f32 = 190.0;
/// Width of the search, and the most it takes of a small window so that the filters fit too.
const SEARCH_WIDTH: f32 = 300.0;
const SEARCH_SHARE: f32 = 0.35;
/// Above the text of an empty list.
const EMPTY_SPACE: f32 = 60.0;
const EMPTY_PICTURE_SIDE: f32 = 96.0;

type Value = fn(&Plugin) -> String;
const COLUMNS: &[(&str, f32, Value)] = &[
    ("Plugin", 240.0, |p| p.name.clone()),
    ("Vendor", 190.0, |p| p.vendor.clone()),
    ("Version", 90.0, |p| p.version.clone().unwrap_or_default()),
    ("Type", 90.0, |p| p.kind.label().into()),
    ("Format", 110.0, |p| p.format.label().into()),
    ("Notes", 200.0, Plugin::issues_text),
];

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Filter {
    #[default]
    All,
    Instruments,
    Effects,
    ToCheck,
}

pub struct ListPage {
    search: String,
    filter: Filter,
    /// Column and direction.
    sort: (usize, bool),
    chosen: Option<usize>,
    /// Positions in the scan, already filtered and sorted.
    rows: Option<Vec<usize>>,
}

impl Default for ListPage {
    fn default() -> Self {
        Self { search: String::new(), filter: Filter::All, sort: (1, true), chosen: None, rows: None }
    }
}

impl ListPage {
    pub fn show(&mut self, ui: &mut egui::Ui, scan: &Scan, picture: &egui::TextureHandle) -> Option<Request> {
        let request = ui
            .horizontal(|ui| {
                crate::title(ui, picture);
                let (total, shown) = (scan.plugins.len(), self.rows.as_ref().map(Vec::len));
                theme::weak(
                    ui,
                    shown
                        .filter(|shown| *shown < total)
                        .map_or(total.to_string(), |shown| format!("{shown} of {total}")),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), menu).inner
            })
            .inner;
        theme::separator(ui);
        if self.filters(ui, scan) {
            self.rows = None;
            // the number near the title is already drawn
            ui.ctx().request_repaint();
        }
        let rows = self.rows.take().unwrap_or_else(|| self.select(scan));
        for error in &scan.errors {
            theme::error(ui, format!("Folder not read: {error}"));
        }
        if rows.is_empty() {
            let reset = self.nothing_to_show(ui, scan, picture);
            self.rows = (!reset).then_some(rows);
            return request;
        }
        // the details of a plugin that the search hides would look like those of the list
        let chosen = self.chosen.filter(|index| rows.contains(index));
        let details = if chosen.is_some() { DETAILS_HEIGHT } else { 0.0 };
        let height = (ui.available_height() - details).max(ROW_HEIGHT * 3.0);
        // in a small window the last columns are reached by scrolling
        let changed = egui::ScrollArea::horizontal().show(ui, |ui| self.table(ui, scan, &rows, height)).inner;
        self.rows = (!changed).then_some(rows);
        if let Some(plugin) = chosen.and_then(|index| scan.plugins.get(index)) {
            theme::card(ui, |ui| self::details(ui, plugin));
        }
        request
    }

    /// Says why the list is empty and what to do; `true` when search and filter were cleared.
    fn nothing_to_show(&mut self, ui: &mut egui::Ui, scan: &Scan, picture: &egui::TextureHandle) -> bool {
        ui.add_space(EMPTY_SPACE);
        ui.vertical_centered(|ui| {
            theme::show_picture(ui, picture, EMPTY_PICTURE_SIDE);
            if !scan.plugins.is_empty() {
                ui.label("No plugin matches the search and the filter.");
                let reset = ui.button("Show all").clicked();
                if reset {
                    (self.search, self.filter) = (String::new(), Filter::All);
                    ui.ctx().request_repaint();
                }
                return reset;
            }
            if !scan.errors.is_empty() {
                ui.label("No VST plugins in what could be read.");
                return false;
            }
            for root in &scan.roots {
                ui.label(format!("No VST plugins in {}", root.display()));
            }
            theme::weak(ui, "Are your plugins in another folder? Choose it from More.");
            false
        })
        .inner
    }

    fn filters(&mut self, ui: &mut egui::Ui, scan: &Scan) -> bool {
        ui.horizontal(|ui| {
            let search = egui::TextEdit::singleline(&mut self.search)
                .hint_text("Search by name, vendor, folder…")
                .margin(egui::Margin::symmetric(12, 8))
                .desired_width(SEARCH_WIDTH.min(ui.available_width() * SEARCH_SHARE));
            let mut changed = ui.add(search).changed();
            let to_check = scan.plugins.iter().filter(|plugin| has_problem(plugin)).count();
            for (filter, text) in [
                (Filter::All, "All".to_string()),
                (Filter::Instruments, "Instruments".into()),
                (Filter::Effects, "Effects".into()),
                (Filter::ToCheck, format!("To check ({to_check})")),
            ] {
                changed |= ui.selectable_value(&mut self.filter, filter, text).changed();
            }
            changed
        })
        .inner
    }

    fn select(&self, scan: &Scan) -> Vec<usize> {
        let search = self.search.to_lowercase();
        let words: Vec<&str> = search.split_whitespace().collect();
        let matches = |plugin: &Plugin| {
            let text = format!("{} {} {}", plugin.name, plugin.vendor, plugin.path.display()).to_lowercase();
            words.iter().all(|word| text.contains(word))
                && match self.filter {
                    Filter::All => true,
                    Filter::Instruments => plugin.kind == Kind::Instrument,
                    Filter::Effects => plugin.kind == Kind::Effect,
                    Filter::ToCheck => has_problem(plugin),
                }
        };
        let mut rows: Vec<usize> =
            (0..scan.plugins.len()).filter(|&index| matches(&scan.plugins[index])).collect();
        let (column, ascending) = self.sort;
        // the name decides between plugins of the same vendor
        rows.sort_by_cached_key(|&index| {
            (sort_key(&COLUMNS[column].2(&scan.plugins[index])), sort_key(&scan.plugins[index].name))
        });
        if !ascending {
            rows.reverse();
        }
        rows
    }

    /// `true` when the order changed.
    fn table(&mut self, ui: &mut egui::Ui, scan: &Scan, rows: &[usize], height: f32) -> bool {
        let mut changed = false;
        let mut table = TableBuilder::new(ui)
            .sense(Sense::click())
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .min_scrolled_height(height)
            .max_scroll_height(height)
            .auto_shrink(false);
        for (index, (_, width, _)) in COLUMNS.iter().enumerate() {
            let is_last = index + 1 == COLUMNS.len();
            let column = if is_last {
                Column::remainder().at_least(80.0)
            } else {
                Column::initial(*width).resizable(true)
            };
            table = table.column(column.clip(true));
        }
        table
            .header(ROW_HEIGHT, |mut header| {
                for (index, (title, ..)) in COLUMNS.iter().enumerate() {
                    let (_, cell) = header.col(|ui| {
                        ui.add(egui::Label::new(RichText::new(*title).weak().strong()).selectable(false));
                        if self.sort.0 == index {
                            sort_arrow(ui, self.sort.1);
                        }
                    });
                    if cell.clicked() {
                        self.sort = (index, self.sort.0 != index || !self.sort.1);
                        changed = true;
                    }
                }
            })
            .body(|body| {
                body.rows(ROW_HEIGHT, rows.len(), |mut row| {
                    let index = rows[row.index()];
                    let plugin = &scan.plugins[index];
                    row.set_selected(self.chosen == Some(index));
                    let values = [
                        plugin.name.clone(),
                        plugin.vendor.clone(),
                        plugin.version.clone().unwrap_or_default(),
                        plugin.kind.label().into(),
                        plugin.format.label().into(),
                        problems(plugin),
                    ];
                    for value in values {
                        row.col(|ui| {
                            ui.add(egui::Label::new(value).selectable(false).truncate());
                        });
                    }
                    if row.response().clicked() {
                        self.chosen = (self.chosen != Some(index)).then_some(index);
                    }
                });
            });
        changed
    }
}

fn menu(ui: &mut egui::Ui) -> Option<Request> {
    let mut request = None;
    ui.menu_button("More", |ui| {
        if ui.button("Look again").clicked() {
            request = Some(Request::LookAgain);
        }
        if ui.button("Choose another folder…").clicked() {
            request = rfd::FileDialog::new().pick_folder().map(|folder| Request::Look(vec![folder]));
        }
        ui.separator();
        if ui.button("Back up plugins (experimental)…").clicked() {
            request = Some(Request::Inventory);
        }
        if ui.button("Restore a backup (experimental)…").clicked() {
            let dialog = rfd::FileDialog::new().set_title("Folder of the backup");
            request = dialog.pick_folder().map(|from| Request::PlanRestore { from, libraries_to: None });
        }
        if request.is_some() {
            ui.close();
        }
    });
    ui.menu_button("Save list", |ui| {
        for (format, text) in [
            (OutputFormat::Xlsx, "Excel"),
            (OutputFormat::Html, "Web page"),
            (OutputFormat::Csv, "CSV"),
            (OutputFormat::Json, "JSON"),
        ] {
            if ui.button(text).clicked() {
                request = Some(Request::Save(format));
                ui.close();
            }
        }
    });
    request
}

fn has_problem(plugin: &Plugin) -> bool {
    plugin.issues.iter().any(Issue::is_problem)
}

fn problems(plugin: &Plugin) -> String {
    plugin.issues.iter().filter(|issue| issue.is_problem()).map(Issue::text).collect::<Vec<_>>().join("; ")
}

fn details(ui: &mut egui::Ui, plugin: &Plugin) {
    egui::ScrollArea::vertical().max_height(DETAILS_HEIGHT - 60.0).auto_shrink(false).show(ui, |ui| {
        egui::Grid::new("details").num_columns(2).spacing([20.0, 6.0]).show(ui, |ui| {
            let vendor = format!("{}   (from: {})", plugin.vendor, plugin.vendor_source.label());
            // what the table cuts comes first: the rest is reached by scrolling
            for (title, value) in [
                ("Name", plugin.name.clone()),
                ("Vendor", vendor),
                ("Notes", plugin.issues_text()),
                ("Path", plugin.path.display().to_string()),
                ("Categories", plugin.categories.join(", ")),
                ("Architecture", plugin.architectures.join(", ")),
                ("Size", human_size(plugin.size)),
                ("Also contains", plugin.also_contains.join(", ")),
                ("Website", plugin.url.clone().unwrap_or_default()),
            ] {
                if !value.is_empty() {
                    theme::weak(ui, title);
                    ui.add(egui::Label::new(value).wrap());
                    ui.end_row();
                }
            }
        });
    });
}

/// Drawn, because the fonts of the window have no arrows.
fn sort_arrow(ui: &mut egui::Ui, ascending: bool) {
    let (area, _) = ui.allocate_exact_size(egui::vec2(8.0, 5.0), Sense::hover());
    let points = if ascending {
        vec![area.left_bottom(), area.center_top(), area.right_bottom()]
    } else {
        vec![area.left_top(), area.right_top(), area.center_bottom()]
    };
    let color = ui.visuals().weak_text_color();
    ui.painter().add(egui::Shape::convex_polygon(points, color, egui::Stroke::NONE));
}
