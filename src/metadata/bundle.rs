//! Finds the parts of a `.vst3` folder: `Contents/<architecture>/…`, `moduleinfo.json`, `Info.plist`.
use super::{Declared, module_info, non_empty};
use crate::files;
use crate::model::Source;
use crate::parameters::{MAX_PLIST_EVENTS, MAX_TEXT_METADATA_BYTES};
use anyhow::{Context, Result, ensure};
use plist::stream::{Event, Reader};
use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

/// Folder names fixed by the VST3 format, best one to read first.
const ARCHITECTURE_FOLDERS: &[(&str, &str)] = &[
    ("x86_64-win", "x64"),
    ("arm64ec-win", "arm64ec"),
    ("arm64x-win", "arm64x"),
    ("arm64-win", "arm64"),
    ("x86-win", "x86"),
    ("MacOS", "macOS"),
    ("x86_64-linux", "x64"),
    ("aarch64-linux", "arm64"),
];

#[derive(Debug, Default)]
pub struct Bundle {
    pub architectures: Vec<String>,
    /// Windows library to read the properties from.
    pub windows_binary: Option<PathBuf>,
    pub has_binary: bool,
}

pub fn inspect(root: &Path) -> Bundle {
    let mut bundle = Bundle::default();
    for (folder, architecture) in ARCHITECTURE_FOLDERS {
        let Some(binary) = first_binary(&root.join("Contents").join(folder)) else { continue };
        bundle.has_binary = true;
        bundle.architectures.push((*architecture).to_string());
        if folder.ends_with("-win") && bundle.windows_binary.is_none() {
            bundle.windows_binary = Some(binary);
        }
    }
    bundle
}

fn first_binary(folder: &Path) -> Option<PathBuf> {
    let mut binaries: Vec<PathBuf> = fs::read_dir(folder)
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file() && !files::is_mac_leftover(path))
        .collect();
    // the plugin itself comes before the libraries next to it
    binaries
        .sort_by_key(|path| (!matches!(files::extension(path).as_str(), "vst3" | "so" | ""), path.clone()));
    binaries.into_iter().next()
}

/// `Ok(None)` when the bundle carries no description.
pub fn declared(root: &Path) -> Result<Option<(Declared, Source)>> {
    // SDK 3.7.5 to 3.7.7 wrote it in Contents, later ones in Contents/Resources
    for relative in ["Contents/Resources/moduleinfo.json", "Contents/moduleinfo.json"] {
        let path = root.join(relative);
        if path.is_file() {
            let bytes = files::read_limited(&path, MAX_TEXT_METADATA_BYTES)?;
            let declared = module_info::parse(&String::from_utf8_lossy(&bytes))?;
            return Ok(Some((declared, Source::ModuleInfo)));
        }
    }
    let plist = root.join("Contents/Info.plist");
    if !plist.is_file() {
        return Ok(None);
    }
    let bytes = files::read_limited(&plist, MAX_TEXT_METADATA_BYTES)?;
    Ok(Some((info_plist(&bytes)?, Source::InfoPlist)))
}

fn info_plist(bytes: &[u8]) -> Result<Declared> {
    let texts = first_level_texts(bytes)?;
    let text = |key: &str| texts.get(key).and_then(|text| non_empty(text));
    Ok(Declared {
        name: text("CFBundleDisplayName").or_else(|| text("CFBundleName")),
        version: text("CFBundleShortVersionString").or_else(|| text("CFBundleVersion")),
        ..Declared::default()
    })
}

/// Read as a stream: a tiny file can describe an endless structure, by naming the same part many times.
fn first_level_texts(bytes: &[u8]) -> Result<HashMap<String, String>> {
    let mut texts = HashMap::new();
    let mut depth = 0;
    let mut key: Option<String> = None;
    for (index, event) in Reader::new(Cursor::new(bytes)).enumerate() {
        ensure!(index < MAX_PLIST_EVENTS, "Info.plist is too complex");
        let event = event.context("Info.plist is not valid")?;
        ensure!(index > 0 || matches!(event, Event::StartDictionary(_)), "Info.plist is not valid");
        match (&event, depth) {
            (Event::StartArray(_) | Event::StartDictionary(_), _) => depth += 1,
            (Event::EndCollection, _) => depth -= 1,
            _ => {}
        }
        // back at the first level after a value, whatever it was
        key = match (event, depth, key) {
            (Event::String(name), 1, None) => Some(name.into_owned()),
            (Event::String(value), 1, Some(key)) => {
                texts.insert(key, value.into_owned());
                None
            }
            (_, 1, _) => None,
            (_, _, key) => key,
        };
    }
    ensure!(depth == 0, "Info.plist is not valid");
    Ok(texts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_texts_of_the_first_level_are_read() {
        let declared = info_plist(
            br#"<?xml version="1.0"?><plist version="1.0"><dict><key>Other</key><dict><key>CFBundleName</key>
            <string>no</string></dict><key>Flag</key><true/><key>CFBundleName</key><string>Echo</string>
            <key>List</key><array><string>CFBundleVersion</string><string>9</string></array>
            <key>CFBundleVersion</key><string>1.2</string></dict></plist>"#,
        )
        .unwrap();
        assert_eq!((declared.name.as_deref(), declared.version.as_deref()), (Some("Echo"), Some("1.2")));
        assert!(info_plist(b"not a plist").is_err());
    }

    /// Thirty lists, each one naming the next ten times: a few hundred bytes for 10^30 values.
    #[test]
    fn a_small_file_cannot_become_endless() {
        const LISTS: u8 = 30;
        // object 0 is the dictionary { "a": object 2 }, object 1 its key, then the lists and a last value
        let mut bytes = b"bplist00\xD1\x01\x02\x51a".to_vec();
        let mut offsets = vec![8u16, 11];
        for list in 2..LISTS + 2 {
            offsets.push(bytes.len() as u16);
            bytes.push(0xAA);
            bytes.extend([list + 1; 10]);
        }
        offsets.push(bytes.len() as u16);
        bytes.push(0x09);
        let table = bytes.len() as u64;
        offsets.iter().for_each(|offset| bytes.extend(offset.to_be_bytes()));
        bytes.extend([0, 0, 0, 0, 0, 0, 2, 1]);
        bytes.extend((offsets.len() as u64).to_be_bytes());
        bytes.extend(0u64.to_be_bytes());
        bytes.extend(table.to_be_bytes());
        assert!(info_plist(&bytes).unwrap_err().to_string().contains("too complex"));
    }
}
