# User guide

## The first time you open it

The programs are not signed with a paid certificate, so the system may stop them once:

- **Windows**: "Windows protected your PC" → *More info* → *Run anyway*.
- **macOS**: open it, close the warning, then *System Settings* → *Privacy & Security* → *Open anyway*.
- **Linux**: extract the archive with `tar -xzf`. The window needs a desktop with OpenGL; the terminal
  program runs on any distribution.

To be sure that a file is the published one, compare it with `SHA256SUMS` in the release.

## Which folders it reads

By default, the folders fixed by the VST3 format:

| System | Folders |
| --- | --- |
| Windows | `C:\Program Files\Common Files\VST3`, `C:\Program Files (x86)\Common Files\VST3`, `%LOCALAPPDATA%\Programs\Common\VST3` |
| macOS | `/Library/Audio/Plug-Ins/VST3`, `~/Library/Audio/Plug-Ins/VST3` |
| Linux | `/usr/lib/vst3`, `/usr/local/lib/vst3`, `~/.vst3` |

Choose another one with *More* → *Choose another folder*, or `--folder PATH` (repeat it for more). VST2 plugins
(`.dll`) in the chosen folders are recognised too. The window also accepts folders when it starts:
`vst3-list-gui PATH…`.

## The list

| Column | Meaning |
| --- | --- |
| Vendor, Plugin, Version | What the plugin declares, or the name of its folder and file |
| Type, Categories | Instrument or effect. Empty when the plugin does not say: it is never guessed |
| Format, Architecture, Size | `VST3 (folder)` is the newer form, a folder that looks like one file |
| Vendor read from | Where the vendor comes from, from the most to the least reliable: `moduleinfo.json`, file properties, folder name, digital signature |
| Declared vendor | What the metadata says, even when another vendor is shown |
| Declared name | What the metadata says, only when it differs from the name shown |
| Also contains | Other plugins inside the same file |
| Notes | See below |

The Excel file and the web page have three parts: the plugins, the plugins of each vendor, and what to check.
CSV (three files) and JSON are there for other programs: `--format xlsx,html,csv,json`.

The files go in the folder `vst3-lists`, next to the program; a new list replaces the old one. If the program is in a
folder where you cannot write, move it, or choose another folder in the terminal with `--out FOLDER`.

## What to check

| Note | What to do |
| --- | --- |
| *Same plugin also in…* | Keep one copy, normally the newer: the DAW may load either |
| *32-bit only* | Modern DAWs do not load it: look for a new version or remove it |
| *Has the extension of a plugin but not its entry point* | A broken file, or a protection the program cannot read. If the DAW opens it, all is well |
| *Cannot be read* | Install the plugin again if the DAW does not see it either |
| *Link to a file that no longer exists* | Delete the link |
| *Not inside a vendor folder* | Only if you sort plugins by vendor: move it into a folder |
| *Not a plugin* | Presets, manuals or leftovers in the plugin folder. Many are needed by a plugin: do not delete them without looking |

These notes are only information: *Declares no vendor and no version*, *The declared vendor differs from the
folder*, *The declared name differs from the file name*.

## Backup and restore

Experimental: see [Portable setup](portability.md).

## Terminal

```bash
vst3-list [--folder PATH]… [--out FOLDER] [--format xlsx,html,csv,json]
vst3-list inventory [--json]
vst3-list backup --to FOLDER [--vendor NAME]… [--plugin NAME]… [--library FOLDER]… [--include-possible] [--apply]
vst3-list restore --from FOLDER [--libraries-to FOLDER] [--apply]
```

`backup` and `restore` only show a preview until you add `--apply`.
