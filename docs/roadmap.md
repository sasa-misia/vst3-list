# Roadmap

What remains, in priority order, with enough context to pick each item up. Decisions:
[decisions/](decisions/README.md). Plans for multi-step items: [plans/](plans/TEMPLATE.md).

## Status (2026-12-21)

Where the work stands, to pick it up later (≤ 30 lines; history goes to `CHANGELOG.md`):

- Version 2.1.1 is released: list, window, inventory, backup, restore. It writes the lists next to the program.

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
| MOV-01 | Move a real studio to a new computer with backup and restore | planned | tested only on temporary folders |
| LIN-01 | Icon of the window on Linux desktops that use Wayland | idea | Wayland takes it from a `.desktop` file, which must be installed; X11 shows the icon already |
| WIN-01 | Choose a plugin in the list with the arrow keys | idea | Tab reaches search, filters and menus, not the rows |
| WIN-02 | Files that are not plugins, in the window | idea | today only the sheet *To check* of the saved list has them, so its number differs from the filter *To check* |
| MAC-01 | Vendor of macOS plugins without `moduleinfo.json` | idea | could come from the bundle identifier |

## Open questions

Decisions waiting for the maintainer, including inferred rules not yet confirmed:

None now.
