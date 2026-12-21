//! Reads Windows executables (.vst3 and .dll): properties, entry points, needed libraries, signer.
use super::{Declared, non_empty, signature};
use crate::parameters::{MAX_PE_IMPORT_BYTES, MAX_PE_NAME_BYTES};
use anyhow::{Context, Result};
use pelite::{PeFile, Wrap};
use std::fs::File;
use std::path::Path;

const MACHINE_X86: u16 = 0x014c;
const MACHINE_X64: u16 = 0x8664;
const MACHINE_ARM64: u16 = 0xaa64;
const MACHINE_ARM64EC: u16 = 0xa641;

#[derive(Debug, Default)]
pub struct PeInfo {
    pub declared: Declared,
    pub architecture: String,
    pub signer: Option<String>,
    pub imports: Vec<String>,
    pub is_vst3: bool,
    pub is_vst2: bool,
    /// Category written in the code, e.g. "Fx|Delay"; only when the file holds a single family.
    pub embedded_categories: Vec<String>,
}

#[allow(unsafe_code)]
pub fn read(path: &Path) -> Result<PeInfo> {
    let file = File::open(path).context("cannot open")?;
    // SAFETY: the map is read-only and dropped here. Truncating the file meanwhile would be needed to
    // break it, and Windows refuses that for mapped files.
    let map = unsafe { memmap2::Mmap::map(&file) }.context("cannot map")?;
    parse(&map)
}

pub fn parse(bytes: &[u8]) -> Result<PeInfo> {
    let pe = PeFile::from_bytes(bytes).map_err(|error| anyhow::anyhow!("not a Windows library: {error}"))?;
    let exports = export_names(&pe);
    let exports_any = |names: &[&str]| exports.iter().any(|export| names.contains(&export.as_str()));
    Ok(PeInfo {
        declared: version_info(&pe),
        architecture: architecture(pe.file_header().Machine),
        signer: pe.security().ok().and_then(|security| signature::signer(security.certificate_data())),
        imports: import_names(&pe),
        is_vst3: exports_any(&["GetPluginFactory"]),
        is_vst2: exports_any(&["VSTPluginMain", "main"]),
        embedded_categories: embedded_categories(bytes),
    })
}

fn architecture(machine: u16) -> String {
    match machine {
        MACHINE_X86 => "x86".into(),
        MACHINE_X64 => "x64".into(),
        MACHINE_ARM64 => "arm64".into(),
        MACHINE_ARM64EC => "arm64ec".into(),
        other => format!("machine {other:#06x}"),
    }
}

fn version_info(pe: &PeFile) -> Declared {
    let Some(info) = pe.resources().ok().and_then(|resources| resources.version_info().ok()) else {
        return Declared::default();
    };
    let strings = info.file_info().strings;
    // the languages come in no fixed order: sort them so that two runs give the same answer
    let mut tables: Vec<_> = strings.iter().collect();
    tables.sort_by_key(|(language, _)| language.to_string());
    let value =
        |key: &str| tables.iter().find_map(|(_, table)| table.get(key).and_then(|text| non_empty(text)));
    let fixed = info.fixed().map(|fixed| {
        let version = fixed.dwFileVersion;
        format!("{}.{}.{}.{}", version.Major, version.Minor, version.Patch, version.Build)
    });
    Declared {
        name: value("ProductName").or_else(|| value("FileDescription")),
        vendor: value("CompanyName"),
        version: value("FileVersion")
            .or_else(|| value("ProductVersion"))
            .or_else(|| fixed.filter(|version| version != "0.0.0.0"))
            .map(|version| version.replace(", ", ".")),
        ..Declared::default()
    }
}

fn export_names(pe: &PeFile) -> Vec<String> {
    read_export_names(pe).unwrap_or_default()
}

/// Read by hand: some linkers (seen in Massive X and the TAL plugins) write these tables at addresses
/// that are not multiples of four, and pelite refuses them although Windows loads them.
fn read_export_names(pe: &PeFile) -> Option<Vec<String>> {
    const EXPORT_DIRECTORY: usize = 0;
    const NAME_COUNT_AT: usize = 24;
    const NAME_TABLE_AT: usize = 32;
    const MAX_NAMES: usize = 100_000;
    let word = |bytes: &[u8], at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let directory = pe.slice_bytes(pe.data_directory().get(EXPORT_DIRECTORY)?.VirtualAddress).ok()?;
    let count = (word(directory, NAME_COUNT_AT)? as usize).min(MAX_NAMES);
    let table = pe.slice_bytes(word(directory, NAME_TABLE_AT)?).ok()?;
    (0..count)
        .map(|index| {
            let name = pe.slice_bytes(word(table, index * 4)?).ok()?;
            let name = &name[..name.len().min(MAX_PE_NAME_BYTES)];
            let end = name.iter().position(|byte| *byte == 0).unwrap_or(name.len());
            Some(String::from_utf8_lossy(&name[..end]).into_owned())
        })
        .collect()
}

/// VST3 plugins register with a text like "Instrument|Synth" or "Fx|EQ". Some toolkits embed the whole
/// list of possible texts: when both families are present nothing can be concluded. Checked against
/// 31 plugins that also declare it in moduleinfo.json: 31 agreed (December 2026).
fn embedded_categories(bytes: &[u8]) -> Vec<String> {
    let effects = category_texts(bytes, b"Fx");
    let instruments = category_texts(bytes, b"Instrument");
    match (effects.is_empty(), instruments.is_empty()) {
        (false, true) => most_precise(effects),
        (true, false) => most_precise(instruments),
        _ => Vec::new(),
    }
}

/// The family is certain; the detail only when a single text gives it.
fn most_precise(mut texts: Vec<String>) -> Vec<String> {
    let family = texts[0].split('|').next().unwrap_or_default().to_string();
    texts.retain(|text| *text != family);
    match texts.as_slice() {
        [only] => only.split('|').map(str::to_string).collect(),
        _ => vec![family],
    }
}

fn category_texts(bytes: &[u8], family: &[u8]) -> Vec<String> {
    const MAX_TEXT: usize = 100;
    let pattern = [&[0], family].concat();
    let mut texts: Vec<String> = memchr::memmem::find_iter(bytes, &pattern)
        .filter_map(|at| {
            let text = &bytes[at + 1..(at + 1 + MAX_TEXT).min(bytes.len())];
            let text = &text[..text.iter().position(|byte| *byte == 0)?];
            let valid = text[family.len()..]
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'|' | b' ' | b'-'));
            let complete = text.len() == family.len() || text[family.len()] == b'|';
            (valid && complete).then(|| String::from_utf8_lossy(text).into_owned())
        })
        .collect();
    texts.sort();
    texts.dedup();
    texts
}

fn import_names(pe: &PeFile) -> Vec<String> {
    let Ok(imports) = pe.imports() else {
        return Vec::new();
    };
    let mut names: Vec<String> = match imports {
        Wrap::T32(imports) => within_limit(imports.iter().filter_map(|dll| dll.dll_name().ok())),
        Wrap::T64(imports) => within_limit(imports.iter().filter_map(|dll| dll.dll_name().ok())),
    };
    names.iter_mut().for_each(|name| *name = name.to_lowercase());
    names.sort();
    names.dedup();
    names
}

/// Thousands of entries can name one endless text: stop when all together are more than any real file has.
fn within_limit<'a>(names: impl Iterator<Item = &'a pelite::util::CStr>) -> Vec<String> {
    let mut bytes = 0;
    names
        .map(|name| name.as_ref())
        .take_while(|name: &&[u8]| {
            bytes += name.len();
            bytes <= MAX_PE_IMPORT_BYTES
        })
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_type_is_read_only_when_unambiguous() {
        assert_eq!(embedded_categories(b"x\0Fx|Delay\0y"), ["Fx", "Delay"]);
        assert_eq!(embedded_categories(b"x\0Fx\0Fx|EQ\0Fx|Delay\0"), ["Fx"]);
        assert_eq!(embedded_categories(b"\0Instrument|Synth\0"), ["Instrument", "Synth"]);
        assert!(embedded_categories(b"\0Instrument\0Fx\0").is_empty());
        assert!(embedded_categories(b"\0Fxyz\0Instruments\0").is_empty());
    }

    #[test]
    fn garbage_is_refused() {
        assert!(parse(b"MZ not really").is_err());
    }
}
