//! Reads and writes the Windows registry keys of plugin vendors; on other systems there are none.
use crate::names;
use crate::places::{Places, PortablePath};
use serde::{Deserialize, Serialize};

/// The only keys ever read or written: one level below these is the vendor.
pub const ROOTS: &[(&str, &str)] =
    &[("HKCU", "Software"), ("HKLM", "SOFTWARE"), ("HKLM", r"SOFTWARE\WOW6432Node")];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub hive: String,
    /// Full key below the hive, e.g. `Software\Arturia\Pigments`.
    pub key: String,
    pub name: String,
    pub data: Data,
}

impl Entry {
    /// What makes it the same value: Windows ignores the case of these names.
    pub fn id(&self) -> (String, String, String) {
        (self.hive.clone(), self.key.to_lowercase(), self.name.to_lowercase())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Data {
    Text(String),
    /// Text that is a path inside a known place: it is rewritten for the new computer.
    Path {
        path: PortablePath,
        /// It ended with a separator, and some programs add a file name to it as it is.
        is_open: bool,
    },
    /// Any other type, as registry type number and hexadecimal bytes.
    Raw {
        kind: u32,
        bytes: String,
    },
}

/// A backup is a file anyone could have edited: accept only keys of a vendor, never of the system.
pub fn is_allowed(hive: &str, key: &str) -> bool {
    ROOTS.iter().any(|(root_hive, root)| {
        let prefix = format!("{}\\", root.to_lowercase());
        let key = key.to_lowercase();
        let Some(rest) = key.strip_prefix(&prefix).filter(|_| *root_hive == hive) else { return false };
        let vendor = rest.split('\\').next().unwrap_or_default();
        !names::is_system(vendor)
    })
}

/// `HKCU\Software\Arturia` for any key below it.
pub fn vendor_key(entry: &Entry) -> String {
    let below = ROOTS.iter().filter(|(hive, root)| {
        *hive == entry.hive && entry.key.to_lowercase().starts_with(&format!("{}\\", root.to_lowercase()))
    });
    let depth = below.map(|(_, root)| root.split('\\').count()).max().unwrap_or(0) + 1;
    let parts: Vec<&str> = entry.key.split('\\').take(depth).collect();
    format!("{}\\{}", entry.hive, parts.join("\\"))
}

pub fn to_data(text: String, places: &Places) -> Data {
    let path = std::path::Path::new(&text);
    match places.to_portable(path).filter(|_| path.is_absolute()) {
        Some(portable) if crate::places::safe_relative(&portable.relative).is_some() => {
            Data::Path { path: portable, is_open: text.ends_with(['\\', '/']) }
        }
        _ => Data::Text(text),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstalledProgram {
    pub name: String,
    pub publisher: String,
}

#[cfg(windows)]
pub use windows::{installed_programs, read_vendor, vendor_keys, write};

#[cfg(windows)]
mod windows {
    use super::{Data, Entry, InstalledProgram, ROOTS, is_allowed, to_data};
    use crate::places::Places;
    use anyhow::{Context, Result, ensure};
    use std::borrow::Cow;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RegType};
    use winreg::{RegKey, RegValue};

    const TYPE_TEXT: u32 = 1;
    const TYPE_EXPANDABLE_TEXT: u32 = 2;

    fn hive(name: &str) -> RegKey {
        RegKey::predef(if name == "HKLM" { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER })
    }

    /// Names found directly below the vendor roots, as (hive, full key, vendor name).
    pub fn vendor_keys() -> Vec<(String, String, String)> {
        let mut keys = Vec::new();
        for (hive_name, root) in ROOTS {
            let Ok(root_key) = hive(hive_name).open_subkey_with_flags(root, KEY_READ) else { continue };
            for vendor in root_key.enum_keys().filter_map(Result::ok) {
                let key = format!("{root}\\{vendor}");
                if is_allowed(hive_name, &key) {
                    keys.push(((*hive_name).to_string(), key, vendor));
                }
            }
        }
        keys
    }

    /// All the values below a key; keys that cannot be opened are reported in `errors`.
    pub fn read_vendor(hive_name: &str, key: &str, places: &Places, errors: &mut Vec<String>) -> Vec<Entry> {
        let mut entries = Vec::new();
        let mut pending = vec![key.to_string()];
        while let Some(key) = pending.pop() {
            let opened = match hive(hive_name).open_subkey_with_flags(&key, KEY_READ) {
                Ok(opened) => opened,
                Err(error) => {
                    errors.push(format!("{hive_name}\\{key}: {error}"));
                    continue;
                }
            };
            for child in opened.enum_keys() {
                match child {
                    Ok(child) => pending.push(format!("{key}\\{child}")),
                    Err(error) => errors.push(format!("{hive_name}\\{key}: {error}")),
                }
            }
            for value in opened.enum_values() {
                let (name, value) = match value {
                    Ok(value) => value,
                    Err(error) => {
                        errors.push(format!("{hive_name}\\{key}: {error}"));
                        continue;
                    }
                };
                let kind = value.vtype.clone() as u32;
                let data = if kind == TYPE_TEXT {
                    to_data(decode(&value.bytes), places)
                } else {
                    let bytes = value.bytes.iter().map(|byte| format!("{byte:02x}")).collect();
                    Data::Raw { kind, bytes }
                };
                entries.push(Entry { hive: hive_name.to_string(), key: key.clone(), name, data });
            }
        }
        entries
    }

    fn decode(bytes: &[u8]) -> String {
        let units: Vec<u16> =
            bytes.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
        String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()
    }

    fn encode(text: &str) -> Vec<u8> {
        text.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect()
    }

    /// Writes one value. Returns `false`, changing nothing, when a value with that name exists.
    pub fn write(entry: &Entry, places: &Places) -> Result<bool> {
        ensure!(is_allowed(&entry.hive, &entry.key), "Key not allowed: {}\\{}", entry.hive, entry.key);
        if let Ok(existing) = hive(&entry.hive).open_subkey_with_flags(&entry.key, KEY_READ)
            && existing.get_raw_value(&entry.name).is_ok()
        {
            return Ok(false);
        }
        let (kind, bytes) = match &entry.data {
            Data::Text(text) => (TYPE_TEXT, encode(text)),
            Data::Path { path, is_open } => {
                let path = places.to_local(path).context("Path not valid on this computer")?;
                let text = path.to_string_lossy().replace('/', "\\");
                let text = text.trim_end_matches('\\');
                (TYPE_TEXT, encode(&format!("{text}{}", if *is_open { "\\" } else { "" })))
            }
            Data::Raw { kind, bytes } => (*kind, from_hex(bytes)?),
        };
        let vtype = reg_type(kind).context("Unknown registry type")?;
        let (key, _) = hive(&entry.hive)
            .create_subkey(&entry.key)
            .with_context(|| format!("Cannot write {}\\{}", entry.hive, entry.key))?;
        key.set_raw_value(&entry.name, &RegValue { bytes: Cow::Owned(bytes), vtype })?;
        Ok(true)
    }

    fn reg_type(kind: u32) -> Option<RegType> {
        Some(match kind {
            0 => RegType::REG_NONE,
            TYPE_TEXT => RegType::REG_SZ,
            TYPE_EXPANDABLE_TEXT => RegType::REG_EXPAND_SZ,
            3 => RegType::REG_BINARY,
            4 => RegType::REG_DWORD,
            7 => RegType::REG_MULTI_SZ,
            11 => RegType::REG_QWORD,
            _ => return None,
        })
    }

    fn from_hex(text: &str) -> Result<Vec<u8>> {
        ensure!(text.is_ascii() && text.len().is_multiple_of(2), "Damaged registry value");
        (0..text.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&text[at..at + 2], 16).context("Damaged registry value"))
            .collect()
    }

    pub fn installed_programs() -> Vec<InstalledProgram> {
        let mut programs = Vec::new();
        for (hive_name, root) in ROOTS {
            let path = format!(r"{root}\Microsoft\Windows\CurrentVersion\Uninstall");
            let Ok(list) = hive(hive_name).open_subkey_with_flags(path, KEY_READ) else { continue };
            for program in list.enum_keys().filter_map(Result::ok) {
                let Ok(key) = list.open_subkey_with_flags(program, KEY_READ) else { continue };
                if let Ok(name) = key.get_value::<String, _>("DisplayName") {
                    let publisher = key.get_value("Publisher").unwrap_or_default();
                    programs.push(InstalledProgram { name, publisher });
                }
            }
        }
        programs
    }
}

#[cfg(not(windows))]
pub use elsewhere::{installed_programs, read_vendor, vendor_keys, write};

#[cfg(not(windows))]
mod elsewhere {
    use super::{Entry, InstalledProgram};
    use crate::places::Places;
    use anyhow::{Result, bail};

    pub fn vendor_keys() -> Vec<(String, String, String)> {
        Vec::new()
    }
    pub fn read_vendor(_: &str, _: &str, _: &Places, _: &mut Vec<String>) -> Vec<Entry> {
        Vec::new()
    }
    pub fn write(_: &Entry, _: &Places) -> Result<bool> {
        bail!("This system has no registry")
    }
    pub fn installed_programs() -> Vec<InstalledProgram> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_vendor_keys_are_allowed() {
        assert!(is_allowed("HKCU", r"Software\Arturia\Pigments"));
        assert!(is_allowed("HKLM", r"SOFTWARE\WOW6432Node\Native Instruments"));
        for (hive, key) in [
            ("HKCU", r"Software\Microsoft\Windows\CurrentVersion\Run"),
            ("HKLM", r"SOFTWARE\WOW6432Node\Microsoft\x"),
            ("HKLM", r"SYSTEM\CurrentControlSet\Services\x"),
            ("HKCU", r"Software\Classes\exefile"),
            ("HKCU", r"Software\Policies\x"),
            ("HKCU", "Software"),
            ("HKLM", r"SOFTWARE\WOW6432Node"),
            ("HKCR", r"Software\Arturia"),
            ("HKCU", r"Software\Khronos\Vulkan\ImplicitLayers"),
            ("HKLM", r"SOFTWARE\OpenSSH"),
        ] {
            assert!(!is_allowed(hive, key), "{hive}\\{key}");
        }
    }
}
