//! The Excel workbook: three sheets, each a table with filters and a header that stays in view.
use super::{COLUMNS, LIST_NAME, Rows, busy, tables};
use crate::model::Scan;
use crate::parameters::MAX_CELL_CHARACTERS;
use anyhow::{Context, Result};
use rust_xlsxwriter::{Color, Format, FormatAlign, Table, TableColumn, TableStyle, Workbook, Worksheet};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

const VENDOR_WIDTHS: &[f64] = &[32.0, 9.0, 120.0];
const CHECK_WIDTHS: &[f64] = &[36.0, 60.0, 110.0];
/// Columns with numbers, so that Excel sorts them as such.
const NUMBERS: &[&str] = &["Size (MB)", "Count"];

pub fn write(scan: &Scan, folder: &Path) -> Result<PathBuf> {
    let path = folder.join(format!("{LIST_NAME}.xlsx"));
    let list_widths: Vec<f64> = COLUMNS.iter().map(|(_, width, _)| *width).collect();
    let sheets =
        [("Plugins", list_widths.as_slice()), ("By vendor", VENDOR_WIDTHS), ("To check", CHECK_WIDTHS)];
    let mut workbook = Workbook::new();
    for ((title, widths), (_, rows)) in sheets.into_iter().zip(tables(scan)) {
        fill(workbook.add_worksheet().set_name(title)?, widths, &rows)?;
    }
    workbook.save(&path).with_context(|| busy(&path))?;
    Ok(path)
}

/// Excel refuses longer texts, and one would stop the whole list.
fn shortened(text: &str) -> Cow<'_, str> {
    match text.char_indices().nth(MAX_CELL_CHARACTERS) {
        None => text.into(),
        Some((end, _)) => format!("{}… (too long for Excel: see the web page)", &text[..end]).into(),
    }
}

fn fill(sheet: &mut Worksheet, widths: &[f64], rows: &Rows) -> Result<()> {
    let cell_format = Format::new().set_align(FormatAlign::Top).set_text_wrap();
    let header_format =
        Format::new().set_bold().set_font_color(Color::White).set_background_color(Color::RGB(0x2F_3B_52));
    for (column, width) in widths.iter().enumerate() {
        sheet.set_column_width(u16::try_from(column)?, *width)?;
    }
    let header = &rows[0];
    for (row, cells) in rows.iter().enumerate().skip(1) {
        for (column, cell) in cells.iter().enumerate().filter(|(_, cell)| !cell.is_empty()) {
            let (row, at) = (u32::try_from(row)?, u16::try_from(column)?);
            match cell.parse::<f64>() {
                Ok(number) if NUMBERS.contains(&header[column].as_str()) => {
                    sheet.write_number_with_format(row, at, number, &cell_format)?;
                }
                // always text, never a formula: metadata comes from third parties
                _ => {
                    sheet.write_string_with_format(row, at, shortened(cell), &cell_format)?;
                }
            }
        }
    }
    let columns: Vec<TableColumn> = header
        .iter()
        .map(|title| TableColumn::new().set_header(title).set_header_format(&header_format))
        .collect();
    let table = Table::new().set_columns(&columns).set_style(TableStyle::Light1);
    // Excel does not accept a table with only its header
    let last_row = u32::try_from(rows.len().max(2) - 1)?;
    sheet.add_table(0, 0, last_row, u16::try_from(header.len() - 1)?, &table)?;
    sheet.set_freeze_panes(1, 0)?;
    Ok(())
}
