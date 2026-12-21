//! Finds what deserves attention: missing metadata, wrong folders, 32-bit leftovers, duplicates.
use crate::model::{Issue, Plugin, Source};
use crate::names;
use crate::scan::Identity;
use std::collections::HashMap;

pub fn identity_issues(identity: &Identity, vendor_folder: &str, architectures: &[String]) -> Vec<Issue> {
    let mut issues = Vec::new();
    if identity.declared_vendor.is_none()
        && identity.declared_name.is_none()
        && identity.name_source == Source::FileName
    {
        issues.push(Issue::NoMetadata);
    }
    // an engine declares itself, not the product: a difference is expected
    if !identity.is_engine
        && identity
            .declared_vendor
            .as_deref()
            .is_some_and(|vendor| !vendor_folder.is_empty() && !names::similar(vendor, vendor_folder))
    {
        issues.push(Issue::VendorDiffersFromFolder);
    }
    if !identity.is_engine
        && identity.declared_name.as_deref().is_some_and(|name| !names::similar(name, &identity.name))
    {
        issues.push(Issue::NameDiffersFromFile);
    }
    if architectures == ["x86"] {
        issues.push(Issue::Only32Bit);
    }
    issues
}

/// Only for people who sort plugins by vendor: on macOS and Linux, or in a folder left as installers
/// make it, most plugins are loose and that is normal.
pub fn mark_outside_vendor_folder(plugins: &mut [Plugin]) {
    let sorted = plugins.iter().filter(|plugin| !plugin.vendor_folder.is_empty()).count();
    if sorted * 2 > plugins.len() {
        for plugin in plugins.iter_mut().filter(|plugin| plugin.vendor_folder.is_empty()) {
            plugin.issues.push(Issue::OutsideVendorFolder);
        }
    }
}

/// Two entries are the same plugin when they have the same name and share the vendor or a VST3 class
/// identifier. Sampler engines reuse one identifier for many products, so it is not enough alone.
pub fn mark_duplicates(plugins: &mut [Plugin]) {
    let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, plugin) in plugins.iter().enumerate() {
        by_name.entry(names::key(&plugin.name)).or_default().push(index);
    }
    by_name.remove("");
    for group in by_name.into_values().filter(|group| group.len() > 1) {
        for &index in &group {
            let others: Vec<String> = group
                .iter()
                .filter(|&&other| other != index && is_copy(&plugins[index], &plugins[other]))
                .map(|&other| {
                    let version = plugins[other].version.as_deref().unwrap_or("no version");
                    format!("{} ({version})", plugins[other].path.display())
                })
                .collect();
            if !others.is_empty() {
                plugins[index].issues.push(Issue::Duplicate(others.join(", ")));
            }
        }
    }
}

fn is_copy(a: &Plugin, b: &Plugin) -> bool {
    let same_vendor = names::key(&a.vendor) == names::key(&b.vendor);
    let same_class = a.class_ids.iter().any(|class| b.class_ids.contains(class));
    (same_vendor || same_class) && same_architecture(a, b)
}

/// The VST2 and the VST3, or the 32 and the 64-bit file, are two editions and not two copies.
fn same_architecture(a: &Plugin, b: &Plugin) -> bool {
    use crate::model::Format::Vst2;
    (a.format == Vst2) == (b.format == Vst2)
        && (a.architectures.is_empty()
            || b.architectures.is_empty()
            || a.architectures.iter().any(|architecture| b.architectures.contains(architecture)))
}
