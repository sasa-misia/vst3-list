# Changelog

What users notice, newest first. Versions follow [semantic versioning](https://semver.org).

## [Unreleased]

### Changed

- New icon, a hand-drawn plug. The window shows it too, instead of a default one, and so should the macOS app
  (not tried on a Mac).

## [2.1.1] - 2026-12-22

### Added

- MIT licence.
- `THIRD_PARTY_LICENSES.txt` in every release: the licences of the Rust crates and fonts inside the programs.

## [2.1.0] - 2026-12-21

The first published files of version 2: everything new is under
[2.0.0](https://github.com/sasa-misia/vst3-list/blob/main/CHANGELOG.md). The macOS files are added after the others and have not
been tried on a Mac.

### Changed

- The lists go in the folder `vst3-lists`, next to the program, instead of the folder you start it from. The window
  writes there too, without asking. `--out` still chooses another folder.

## [2.0.0] - 2026-12-21

Written again from scratch, as one program with a window and a terminal version.

### Added

- Name, vendor, version, type, categories and architecture are read from the plugin itself.
- A window with search, filters and details.
- Excel file with filters, and a web page with search that works offline. CSV and JSON on request.
- Reports copies of the same plugin, 32-bit plugins, broken links and files that are not plugins.
- `inventory`: folders, registry keys, libraries and licence managers each vendor depends on.
- `backup` and `restore`, to carry plugins to another computer.
- Programs for macOS and Linux, besides Windows. VST3 plugins that are folders are read too.

### Changed

- The standard result is one Excel file, `VST3_List.xlsx`, instead of CSV files. `--format csv` still writes those.
- The list by vendor has one row per vendor instead of one column.
- Folder and output are options instead of questions.

### Removed

- The Python version; it stays in the history of the repository.
