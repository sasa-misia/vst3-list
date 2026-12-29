# Roadmap

What remains, in priority order, with enough context to pick each item up. Decisions:
[decisions/](decisions/README.md). Plans for multi-step items: [plans/](plans/TEMPLATE.md).

## Status (2026-12-29)

Where the work stands, to pick it up later (≤ 30 lines; history goes to `CHANGELOG.md`):

- Version 2.2.0 is released: list, window, inventory; backup and restore, also of single plugins and sample libraries,
  are experimental until MOV-01 has worked. It writes the lists next to the program.

## Backlog

One row per item, updated in the same change that starts, finishes or finds part of it. Read it
before proposing work, to avoid duplicates. Ids never change and are never reused (an area
prefix and a number: `API-03`); a duplicate shows with
`grep -oE '^\| [A-Z]+-[0-9]+' docs/roadmap.md | sort | uniq -d`. Status: `idea`, `planned`,
`in-progress`, `partial`, `blocked`, `done` — `done` only when verified, and removed once
released. A fact not verified says so.

| Id | Item | Status | Notes, plan, links |
| --- | --- | --- | --- |
| REL-01 | Signed programs for Windows and macOS | idea | needs paid certificates; without them the system shows a warning |
| MOV-01 | Move a real studio to a new computer with backup and restore | planned | tested only on temporary folders: until then backup and restore are marked experimental. Start with 3 or 4 vendors without special protection |
| MOV-02 | Sample libraries in the backup, restored in a folder of the user's choice | partial | works on test folders, registry paths corrected; paths that programs keep in their own files are not. [Plan](plans/migration.md) |
| MOV-03 | Choose single plugins, not only vendors | partial | works on test folders; the data of the vendor comes whole. [Plan](plans/migration.md) |
| MOV-04 | What to do with the licences before leaving the old computer | partial | steps for iLok, Native Instruments, Arturia and Waves; the others are named without steps. [Plan](plans/migration.md) |
| MOV-05 | Move a library or a data folder to another disk, leaving a link in its place, and check the links after an update | planned | needs a decision, see the open questions. [Plan](plans/migration.md) |
| LIN-01 | Icon of the window on Linux desktops that use Wayland | idea | Wayland takes it from a `.desktop` file, which must be installed; X11 shows the icon already |
| WIN-01 | Choose a plugin in the list with the arrow keys | idea | Tab reaches search, filters and menus, not the rows |
| WIN-02 | Files that are not plugins, in the window | idea | today only the sheet *To check* of the saved list has them, so its number differs from the filter *To check* |
| MAC-01 | Vendor of macOS plugins without `moduleinfo.json` | idea | could come from the bundle identifier |

## Open questions

Decisions waiting for the maintainer, including inferred rules not yet confirmed:

- MOV-05 would move real folders of this computer, while product rules 1 and 2 speak only of backup and restore. May the
  program do it, on request and after a preview, keeping the original until the user confirms?
