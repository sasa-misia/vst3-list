//! Compares names written differently by people, folders and metadata.
use crate::parameters::{
    ENGINES, LEGAL_SUFFIXES, MAX_SORTED_CHARACTERS, MIN_FUZZY_NAME_LENGTH, PLACEHOLDER_VENDORS,
    SYSTEM_FOLDERS,
};

/// Lower-case letters and digits only, without the legal form: "Native Instruments GmbH" and
/// "native-instruments" give the same key.
pub fn key(name: &str) -> String {
    let lower = name.to_lowercase();
    let mut words: Vec<&str> =
        lower.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    while words.len() > 1 && words.last().is_some_and(|last| LEGAL_SUFFIXES.contains(last)) {
        words.pop();
    }
    words.concat()
}

pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (key(a), key(b));
    !a.is_empty() && a == b
}

/// Same name, or one that contains the other starting from a whole word: "TAL" and "TAL Software GmbH",
/// "Crow Hill" and "The Crow Hill", "Arturia" and "ArturiaSC", but not "Audec" and "claude-cli".
pub fn similar(a: &str, b: &str) -> bool {
    same(a, b) || contains_name(a, b) || contains_name(b, a)
}

fn contains_name(long: &str, short: &str) -> bool {
    const MIN_LETTERS: usize = 3;
    let lower = long.to_lowercase();
    let words: Vec<&str> =
        lower.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    let short = key(short);
    let letters = short.chars().count();
    // a short name must be made of whole words at the beginning: "SSL" is not "SSLabs"
    let whole_words = (1..=words.len()).any(|count| words[..count].concat() == short);
    (letters >= MIN_LETTERS && whole_words)
        || (letters >= MIN_FUZZY_NAME_LENGTH
            && (0..words.len()).any(|start| words[start..].concat().starts_with(&short)))
}

/// Orders text as people read it, without capitals and with numbers by their value: "1.9" comes before
/// "1.10". The web page does the same in the browser.
pub fn sort_key(text: &str) -> String {
    // digits of the largest number that fits in 64 bits: longer ones are not versions
    const WIDTH: usize = 20;
    let mut key = String::new();
    let mut number = String::new();
    for letter in text.chars().take(MAX_SORTED_CHARACTERS).flat_map(char::to_lowercase).chain(['\0']) {
        if letter.is_ascii_digit() {
            number.push(letter);
            continue;
        }
        if !number.is_empty() {
            key += &format!("{:0>WIDTH$}", number.trim_start_matches('0'));
            number.clear();
        }
        key.push(letter);
    }
    key
}

pub fn is_placeholder(vendor: &str) -> bool {
    let key = key(vendor);
    key.is_empty() || PLACEHOLDER_VENDORS.contains(&key.as_str())
}

/// A folder or registry key that belongs to the system and never to a vendor of plugins.
pub fn is_system(name: &str) -> bool {
    let key = key(name);
    key.is_empty()
        || key.starts_with("microsoft")
        || key.starts_with("windows")
        || SYSTEM_FOLDERS.contains(&key.as_str())
}

pub fn is_engine(name: &str) -> bool {
    let name = key(name);
    ENGINES.iter().any(|engine| name.contains(&key(engine)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spelling_and_legal_form_do_not_matter() {
        assert!(same("Native Instruments GmbH", "native-instruments"));
        assert!(same("AnalogObsession", "Analog Obsession"));
        assert!(same("BABY Audio", "Baby Audio"));
        assert!(!same("Waves", "Waldorf"));
        assert!(!same("", ""));
    }

    #[test]
    fn short_names_match_only_when_equal() {
        assert!(similar("Crow Hill", "The Crow Hill"));
        assert!(similar("TAL", "TAL Software GmbH"));
        assert!(!similar("SSL", "SSLabs"));
        assert!(!similar("", "Anything"));
        assert!(similar("Arturia", "ArturiaSC"));
        assert!(!similar("Audec", "claude-cli-nodejs"));
    }

    #[test]
    fn a_vendor_called_like_a_legal_form_survives() {
        assert_eq!(key("AB"), "ab");
    }

    #[test]
    fn numbers_are_ordered_by_value() {
        let mut versions = ["10.0", "1.10.0", "", "1.9.0", "1.9"];
        versions.sort_by_key(|version| sort_key(version));
        assert_eq!(versions, ["", "1.9", "1.9.0", "1.10.0", "10.0"]);
        assert!(sort_key("fx 2") < sort_key("Fx 10"));
        // what a damaged file declares cannot fill the memory
        assert_eq!(sort_key(&"1a".repeat(1_000_000)), sort_key(&"1a".repeat(MAX_SORTED_CHARACTERS)));
    }

    #[test]
    fn templates_and_engines_are_recognised() {
        assert!(is_placeholder("yourcompany"));
        assert!(is_placeholder("  "));
        assert!(is_engine("Maize Sampler Player"));
        assert!(!is_engine("Arturia"));
    }
}
