//! Reads what a plugin declares about itself, without ever loading or running it.
pub mod bundle;
pub mod module_info;
pub mod pe;
pub mod signature;

/// Values found in one file; `None` always means "not declared".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Declared {
    pub name: Option<String>,
    pub vendor: Option<String>,
    pub version: Option<String>,
    pub url: Option<String>,
    pub sdk: Option<String>,
    pub categories: Vec<String>,
    pub class_ids: Vec<String>,
    pub class_names: Vec<String>,
}

/// Empty text in the metadata is the same as no text.
pub fn non_empty(text: &str) -> Option<String> {
    let text = text.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    (!text.is_empty()).then(|| text.to_string())
}
