//! Finds VST plugins, reads their metadata without running them, and moves them between computers.
pub mod backup;
pub mod checks;
pub mod dependencies;
pub mod export;
pub mod files;
pub mod metadata;
pub mod model;
pub mod names;
pub mod parameters;
pub mod places;
pub mod registry;
pub mod restore;
pub mod scan;
