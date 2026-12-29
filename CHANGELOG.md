# Changelog

What users notice, newest first. Versions follow [semantic versioning](https://semver.org).

## [Unreleased]

### Fixed

- On the backup page the box of each vendor is level with its name.

## [2.2.0] - 2026-12-29

**Moving plugins to another computer is experimental**: backup and restore were tried only on test folders, never with a
real move. Keep the old computer as it is until everything works on the new one. The macOS files are added after the
others and have not been tried on a Mac.

### Added

- The window says why the list is empty, and how many plugins the search and the filter leave ("3 of 72").
- A backup can take single plugins (`--plugin`, or their boxes in the window) and sample libraries from any disk
  (`--library`). On the new computer you choose where the libraries go (`--libraries-to`), and the
  registry values that are just a path follow.
- The inventory and the backup say how to free the licences before leaving the old computer: steps for iLok, Native
  Instruments, Arturia and Waves. Only Windows tells which managers are installed.

### Changed

- Backup and restore are marked experimental: they were never tried by moving a real studio.
- New icon, a hand-drawn plug. The window shows it too, instead of a default one, and so should the macOS app
  (not tried on a Mac).
- The window takes the petrol and cream of the icon, with a few hand-drawn lines, in the light and in the dark theme.
- In the lists, names and versions are ordered by the value of their numbers: 1.9 comes before 1.10.

### Fixed

- An edited backup could reach a folder of the system through its short name (`MICROS~1`) or a link of Windows, and a
  name in it could rewrite the text of the terminal. A restored program never gets the right to run as its owner.
- A folder given twice, or inside another one, is read once: its plugins no longer look like copies of themselves.
- A backup is refused also when its folder is one being copied but written in another way, or reached through a link.
- In the terminal, the list is written also when another program reads only the first lines (`vst3-list | head`).
- An output that cannot be written, for example on a full disk, ends with an error and not as a success.
- The lists contain complete paths also when `--folder` is a relative one.
- The window reports a wrong folder given when it starts, instead of silently reading the standard ones.
- *Look again* after a folder that could not be read tries that folder again, instead of showing an empty list.
- With the light theme the search field is visible and the chosen filter readable; errors are easier to read in both
  themes.
- In a small window the last columns of the list can be reached, and the filters fit.
- The details of a plugin start with notes and path, and disappear when the search hides that plugin.
- "1 plugin" and "1 file" instead of "1 plugins" and "1 files".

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
