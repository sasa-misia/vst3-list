//! The list as one web page that works offline: search, filters, sorting, light and dark.
use super::{Rows, tables};
use crate::model::Scan;

const TEMPLATE: &str = include_str!("page.html");

pub fn page(scan: &Scan) -> String {
    let titles = ["Plugins", "By vendor", "To check"];
    let sections: String =
        titles.iter().zip(tables(scan)).map(|(title, (_, rows))| section(title, &rows)).collect();
    TEMPLATE.replace("<!--SECTIONS-->", &sections)
}

fn section(title: &str, rows: &Rows) -> String {
    let line = |cells: &[String], tag: &str| -> String {
        let cells: String = cells.iter().map(|cell| format!("<{tag}>{}</{tag}>", escape(cell))).collect();
        format!("<tr>{cells}</tr>\n")
    };
    let body: String = rows[1..].iter().map(|cells| line(cells, "td")).collect();
    format!(
        "<section data-title=\"{title}\"><table><thead>{}</thead><tbody>{body}</tbody></table></section>",
        line(&rows[0], "th")
    )
}

/// Metadata comes from third parties: it is shown as text and can never become part of the page.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_cannot_add_code_to_the_page() {
        let rows = vec![vec!["Plugin".to_string()], vec!["<script>x</script>".to_string()]];
        let html = section("Plugins", &rows);
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
    }

    #[test]
    fn the_template_has_a_place_for_the_tables() {
        assert_eq!(TEMPLATE.matches("<!--SECTIONS-->").count(), 1);
    }
}
