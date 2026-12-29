//! Small file system helpers shared by the scan, the inventory and the backup.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Everything found below a folder. Links are listed apart and never followed, so a loop or a link to
/// another disk cannot make a visit endless.
#[derive(Debug, Default)]
pub struct Tree {
    pub files: Vec<(PathBuf, u64)>,
    pub links: Vec<PathBuf>,
    pub errors: Vec<String>,
}

impl Tree {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|(_, size)| size).sum()
    }
}

pub fn tree(root: &Path) -> Tree {
    let mut found = Tree::default();
    let mut pending = vec![root.to_path_buf()];
    while let Some(folder) = pending.pop() {
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) => {
                found.errors.push(format!("{}: {error}", folder.display()));
                continue;
            }
        };
        for entry in entries {
            match entry.and_then(|entry| Ok((entry.path(), entry.file_type()?, entry))) {
                Ok((path, kind, _)) if kind.is_symlink() => found.links.push(path),
                Ok((path, kind, _)) if kind.is_dir() => pending.push(path),
                Ok((path, _, entry)) => match entry.metadata() {
                    Ok(metadata) => found.files.push((path, metadata.len())),
                    Err(error) => found.errors.push(format!("{}: {error}", path.display())),
                },
                Err(error) => found.errors.push(format!("{}: {error}", folder.display())),
            }
        }
    }
    found.files.sort();
    found
}

/// The same folder written in another way, or reached through a link, gives the same path. On the drives, some
/// virtual or on the network, that cannot tell the real path, it is only made complete.
/// Of a path that does not exist yet, the part that does is made real.
pub fn real_path(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let real = path.ancestors().find_map(|known| {
        let missing = path.strip_prefix(known).ok()?;
        let known = fs::canonicalize(known).ok()?;
        // joining nothing would add a separator
        Some(if missing.as_os_str().is_empty() { known } else { known.join(missing) })
    });
    real.unwrap_or(path)
}

/// Text from outside, made safe to show on one line: control characters could rewrite what the terminal
/// already shows, and those that change the direction of the text could disguise a name.
pub fn printable(text: &str) -> String {
    text.chars().map(|letter| if is_deceptive(letter) { '\u{fffd}' } else { letter }).collect()
}

pub fn is_deceptive(letter: char) -> bool {
    letter.is_control()
        || matches!(letter, '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Lower-case extension without the dot; empty when there is none.
pub fn extension(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Hidden files macOS leaves on other disks.
pub fn is_mac_leftover(path: &Path) -> bool {
    let name = file_name(path);
    name.starts_with("._") || name == ".DS_Store" || name == "__MACOSX"
}

pub fn read_limited(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let size = fs::metadata(path)?.len();
    if size > limit {
        return Err(io::Error::other(format!("{size} bytes, more than the {limit} expected")));
    }
    fs::read(path)
}

/// "1 plugin", "2 plugins": for the words whose plural only adds an "s".
pub fn counted(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 { format!("{bytes} B") } else { format!("{value:.1} {}", UNITS[unit]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_thing_is_not_plural() {
        assert_eq!(counted(0, "plugin"), "0 plugins");
        assert_eq!(counted(1, "plugin"), "1 plugin");
        assert_eq!(counted(2, "registry value"), "2 registry values");
    }
}
