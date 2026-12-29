# Code map — where to look, what to reuse

The short, hand-written part of the map: the shared building blocks a change must reuse instead
of copying, and the files many changes touch. For every source file with its one-line purpose,
run `agents codemap` (generated on demand, never committed).

## Reuse before writing

A second implementation of one of these is a bug waiting to happen (two rules that drift apart).
Add a row whenever a shared building block appears.

| Need | Use |
| --- | --- |
| Compare two names | `names::same`, `names::similar` |
| Order names and versions | `names::sort_key` |
| "1 file", "2 files" | `files::counted` |
| The folders to read | `places::plugin_folders` |
| Visit a folder | `files::tree` |
| A path valid on another computer | `places::Places` |
| Copy a file and check it | `backup::copy_checked` |
| A name of the system, not of a vendor | `names::is_system` |
| A new column of the list | `COLUMNS` in `src/export/mod.rs` |
| Progress and stop in the window | `gui/job.rs` |
| Colours, buttons, cards, hand-drawn lines | `gui/theme.rs` (same file as in wav2flac-samples-converter: change both) |
| Licences of the crates | `scripts/licenses.py` (same file as in wav2flac: change both) |

## Hot spots (touched by most changes)

Claim one on the board before editing (`agents claim <slug> <you>`), keep the edit to your own
paragraph, rebase early ([parallel work](agents/parallel-work.md)).

| File                       | Why it is hot                         |
| -------------------------- | ------------------------------------- |
| `CHANGELOG.md`             | every user-visible change adds a line |
| `docs/roadmap.md` (Status) | every finished step updates it        |
| `src/parameters.rs`        | every table and limit                 |
| `src/model.rs`             | every new value read from a plugin    |

## Large files

Read the part you need (search first, then a line range); split them along their seams when a
change makes them grow.

None yet.
