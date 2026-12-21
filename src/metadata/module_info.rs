//! Reads `moduleinfo.json`, the description VST3 bundles have carried since SDK 3.7.5 (JSON5 syntax).
use super::{Declared, non_empty};
use crate::parameters::MAX_JSON_DEPTH;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;

const AUDIO_CLASS: &str = "Audio Module Class";

#[derive(Deserialize)]
struct ModuleInfo {
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "Version", default)]
    version: String,
    #[serde(rename = "Factory Info", default)]
    factory: Factory,
    #[serde(rename = "Classes", default)]
    classes: Vec<Class>,
}

#[derive(Deserialize, Default)]
struct Factory {
    #[serde(rename = "Vendor", default)]
    vendor: String,
    #[serde(rename = "URL", default)]
    url: String,
}

#[derive(Deserialize)]
struct Class {
    #[serde(rename = "CID", default)]
    cid: String,
    #[serde(rename = "Category", default)]
    category: String,
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "Vendor", default)]
    vendor: String,
    #[serde(rename = "Version", default)]
    version: String,
    #[serde(rename = "SDKVersion", default)]
    sdk: String,
    #[serde(rename = "Sub Categories", default)]
    sub_categories: Vec<String>,
}

pub fn parse(text: &str) -> Result<Declared> {
    ensure!(depth(text) <= MAX_JSON_DEPTH, "moduleinfo.json has too many levels");
    let info: ModuleInfo =
        json5::from_str(text.trim_start_matches('\u{feff}')).context("moduleinfo.json is not valid")?;
    let audio: Vec<&Class> = info.classes.iter().filter(|class| class.category == AUDIO_CLASS).collect();
    let first = audio.first();
    // one class: its name is the plugin's; a shell with many is named by the module
    let name = match audio.as_slice() {
        [only] => non_empty(&only.name).or_else(|| non_empty(&info.name)),
        _ => non_empty(&info.name),
    };
    let mut categories: Vec<String> = Vec::new();
    for category in audio.iter().flat_map(|class| &class.sub_categories) {
        if !categories.contains(category) {
            categories.push(category.clone());
        }
    }
    Ok(Declared {
        name,
        vendor: first.and_then(|class| non_empty(&class.vendor)).or_else(|| non_empty(&info.factory.vendor)),
        version: first.and_then(|class| non_empty(&class.version)).or_else(|| non_empty(&info.version)),
        url: non_empty(&info.factory.url),
        sdk: first.and_then(|class| non_empty(&class.sdk)),
        categories,
        class_ids: audio.iter().filter_map(|class| non_empty(&class.cid)).collect(),
        class_names: audio.iter().filter_map(|class| non_empty(&class.name)).collect(),
    })
}

/// Deepest level of brackets, outside texts and comments: the JSON reader has no limit of its own, and
/// millions of levels would end the program.
fn depth(text: &str) -> usize {
    let bytes = text.as_bytes();
    let (mut at, mut open, mut deepest) = (0, 0usize, 0);
    while let Some(byte) = bytes.get(at) {
        match byte {
            b'"' | b'\'' => at = end_of_text(bytes, at),
            b'/' if bytes.get(at + 1) == Some(&b'/') => at = find(bytes, at, b"\n"),
            b'/' if bytes.get(at + 1) == Some(&b'*') => at = find(bytes, at + 2, b"*/") + 1,
            b'[' | b'{' => {
                open += 1;
                deepest = deepest.max(open);
            }
            b']' | b'}' => open = open.saturating_sub(1),
            _ => {}
        }
        at += 1;
    }
    deepest
}

fn end_of_text(bytes: &[u8], start: usize) -> usize {
    let mut at = start + 1;
    while at < bytes.len() && bytes[at] != bytes[start] {
        at += 1 + usize::from(bytes[at] == b'\\');
    }
    at
}

fn find(bytes: &[u8], from: usize, what: &[u8]) -> usize {
    let rest = bytes.get(from..).unwrap_or_default();
    memchr::memmem::find(rest, what).map_or(bytes.len(), |found| from + found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_json_with_trailing_commas() {
        let declared = parse(
            r#"{ "Name": "Romplur", "Version": "1.7.2",
              "Factory Info": { "Vendor": "StudioLinked", "URL": "https://x.test", "Flags": {"Unicode": true,}, },
              "Classes": [
                { "CID": "AA", "Category": "Audio Module Class", "Name": "Romplur", "Vendor": "StudioLinked",
                  "Version": "1.7.2", "SDKVersion": "VST 3.7.8", "Sub Categories": ["Instrument", "Synth",],
                  "Cardinality": 2147483647, "Snapshots": [], },
                { "CID": "BB", "Category": "Component Controller Class", "Name": "Romplur", },
              ], }"#,
        )
        .unwrap();
        assert_eq!(declared.vendor.as_deref(), Some("StudioLinked"));
        assert_eq!(declared.categories, ["Instrument", "Synth"]);
        assert_eq!(declared.class_ids, ["AA"]);
    }

    #[test]
    fn endless_levels_are_refused() {
        let hostile = format!("{{ \"x\": {}", "[".repeat(1_000_000));
        assert!(parse(&hostile).is_err());
        assert_eq!(depth(r#"{ "a[[[": ['\'[', 1], /* [[[ */ b: {} } // [[["#), 2);
    }

    #[test]
    fn missing_values_stay_missing() {
        let declared = parse(r#"{ "Name": "", "Classes": [] }"#).unwrap();
        assert_eq!(declared, Declared::default());
        assert!(parse("not json").is_err());
    }
}
