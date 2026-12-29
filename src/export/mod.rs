//! Writes the list: Excel, web page, CSV and JSON, all built from the same tables.
mod html;
mod xlsx;

use crate::files::counted;
use crate::model::{Plugin, Scan};
use crate::names::sort_key;
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum OutputFormat {
    /// Excel, with filters
    Xlsx,
    /// Page to search and sort in any browser, also offline
    Html,
    /// For importing into other programs
    Csv,
    /// Everything that was read, for scripts
    Json,
}

type Column = (&'static str, f64, fn(&Plugin) -> String);

/// Title, width in Excel, value: the one definition of the detailed list.
const COLUMNS: &[Column] = &[
    ("Vendor", 24.0, |p| p.vendor.clone()),
    ("Plugin", 32.0, |p| p.name.clone()),
    ("Version", 12.0, |p| p.version.clone().unwrap_or_default()),
    ("Type", 11.0, |p| p.kind.label().into()),
    ("Categories", 24.0, |p| p.categories.join(", ")),
    ("Format", 13.0, |p| p.format.label().into()),
    ("Architecture", 13.0, |p| p.architectures.join(", ")),
    ("Size (MB)", 10.0, |p| format!("{:.1}", p.size as f64 / 1e6)),
    ("Folder", 24.0, |p| match p.group.as_str() {
        "" => p.vendor_folder.clone(),
        group => format!("{}/{group}", p.vendor_folder),
    }),
    ("Vendor read from", 20.0, |p| p.vendor_source.label().into()),
    ("Declared vendor", 22.0, |p| p.declared_vendor.clone().unwrap_or_default()),
    ("Declared name", 24.0, |p| p.declared_name.clone().unwrap_or_default()),
    ("Also contains", 24.0, |p| p.also_contains.join(", ")),
    ("Website", 26.0, |p| p.url.clone().unwrap_or_default()),
    ("Notes", 50.0, Plugin::issues_text),
    ("Path", 80.0, |p| p.path.display().to_string()),
];

pub const LIST_NAME: &str = "VST3_List";
pub const VENDORS_NAME: &str = "VST3_ByVendor";
pub const CHECK_NAME: &str = "VST3_2Check";

/// Folder of the lists, made next to the program.
pub const OUTPUT_FOLDER: &str = "vst3-lists";

/// Where the lists go when no folder is chosen: always the same place, wherever the program is started from.
pub fn default_folder() -> Result<PathBuf> {
    let program = std::env::current_exe().context("Cannot tell where this program is")?;
    Ok(folder_beside(&program))
}

fn folder_beside(program: &Path) -> PathBuf {
    // on macOS the window is a file inside `vst3-list.app`, which must stay as it was signed
    let app = program.ancestors().find(|path| path.extension().is_some_and(|extension| extension == "app"));
    app.unwrap_or(program).with_file_name(OUTPUT_FOLDER)
}

/// Writes the chosen formats and returns the files created.
pub fn write(scan: &Scan, folder: &Path, formats: &[OutputFormat]) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(folder).with_context(|| format!("Cannot create {}", folder.display()))?;
    let mut written = Vec::new();
    for format in formats {
        match format {
            OutputFormat::Xlsx => written.push(xlsx::write(scan, folder)?),
            OutputFormat::Html => {
                let path = folder.join(format!("{LIST_NAME}.html"));
                fs::write(&path, html::page(scan)).with_context(|| busy(&path))?;
                written.push(path);
            }
            OutputFormat::Csv => {
                for (name, rows) in tables(scan) {
                    written.push(write_csv(&folder.join(format!("{name}.csv")), &rows)?);
                }
            }
            OutputFormat::Json => {
                let path = folder.join(format!("{LIST_NAME}.json"));
                fs::write(&path, serde_json::to_string_pretty(scan)?).with_context(|| busy(&path))?;
                written.push(path);
            }
        }
    }
    Ok(written)
}

type Rows = Vec<Vec<String>>;

fn tables(scan: &Scan) -> [(&'static str, Rows); 3] {
    [(LIST_NAME, list_rows(scan)), (VENDORS_NAME, vendor_rows(scan)), (CHECK_NAME, check_rows(scan))]
}

fn list_rows(scan: &Scan) -> Rows {
    let header = COLUMNS.iter().map(|(title, ..)| (*title).to_string()).collect();
    let rows = scan.plugins.iter().map(|p| COLUMNS.iter().map(|(_, _, value)| value(p)).collect());
    std::iter::once(header).chain(rows).collect()
}

/// One row per vendor: how many plugins, and which.
fn vendor_rows(scan: &Scan) -> Rows {
    let mut vendors: BTreeMap<(String, String), (String, Vec<&str>)> = BTreeMap::new();
    for plugin in &scan.plugins {
        let vendor = if plugin.vendor.is_empty() { "_Unknown" } else { &plugin.vendor };
        let entry = vendors
            // the first part only orders: "Lab 7" and "Lab 07" are two vendors
            .entry((sort_key(vendor), vendor.to_lowercase()))
            .or_insert_with(|| (vendor.to_string(), Vec::new()));
        entry.1.push(&plugin.name);
    }
    let header = vec!["Vendor".into(), "Count".into(), "Plugins".into()];
    let rows = vendors
        .into_values()
        .map(|(name, plugins)| vec![name, plugins.len().to_string(), plugins.join(", ")]);
    std::iter::once(header).chain(rows).collect()
}

fn check_rows(scan: &Scan) -> Rows {
    let mut rows = vec![vec!["What".to_string(), "Why".to_string(), "Path".to_string()]];
    for plugin in &scan.plugins {
        for issue in plugin.issues.iter().filter(|issue| issue.is_problem()) {
            rows.push(vec![plugin.name.clone(), issue.text(), plugin.path.display().to_string()]);
        }
    }
    // presets and pictures come by the hundred: one row per folder and type is enough to judge them
    let mut groups: BTreeMap<(String, &str, String), usize> = BTreeMap::new();
    for extra in &scan.extra_files {
        let folder = extra.path.parent().map(|path| path.display().to_string()).unwrap_or_default();
        *groups.entry((folder, extra.reason, crate::files::extension(&extra.path))).or_default() += 1;
    }
    for ((folder, reason, extension), count) in groups {
        let kind = if extension.is_empty() { "without extension".into() } else { format!(".{extension}") };
        rows.push(vec![format!("{} {kind}", counted(count, "file")), reason.to_string(), folder]);
    }
    rows.extend(scan.errors.iter().map(|error| {
        vec!["Folder not read".to_string(), "The list may be incomplete".to_string(), error.clone()]
    }));
    rows
}

fn busy(path: &Path) -> String {
    format!("Cannot write {} (is it open in Excel?)", path.display())
}

/// Text starting like a formula would be run by Excel when the CSV is opened. Metadata comes from
/// third parties, so it is neutralised with an apostrophe, also after a semicolon: where the comma is for
/// decimals, as in Italy, Excel starts a new cell there.
fn safe_cell(text: &str) -> String {
    let is_formula = |part: &str| part.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let parts = text.split(';').map(|part| if is_formula(part) { format!("'{part}") } else { part.into() });
    parts.collect::<Vec<String>>().join(";")
}

fn write_csv(path: &Path, rows: &Rows) -> Result<PathBuf> {
    // the byte order mark tells Excel that the text is UTF-8
    let mut bytes = "\u{feff}".as_bytes().to_vec();
    {
        let mut writer = csv::Writer::from_writer(&mut bytes);
        for row in rows {
            writer.write_record(row.iter().map(|cell| safe_cell(cell)))?;
        }
        writer.flush()?;
    }
    fs::write(path, bytes).with_context(|| busy(path))?;
    Ok(path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::{folder_beside, safe_cell};
    use std::path::Path;

    #[test]
    fn lists_go_next_to_the_program() {
        assert_eq!(folder_beside(Path::new("tools/vst3-list")), Path::new("tools/vst3-lists"));
        let inside_app = Path::new("tools/vst3-list.app/Contents/MacOS/vst3-list-gui");
        assert_eq!(folder_beside(inside_app), Path::new("tools/vst3-lists"));
    }

    #[test]
    fn formulas_in_metadata_are_neutralised() {
        assert_eq!(safe_cell("=1+1"), "'=1+1");
        assert_eq!(safe_cell("Serum"), "Serum");
        assert_eq!(safe_cell("x;=1+1;y"), "x;'=1+1;y");
    }
}
