# Plan — Move plugins and libraries, to another computer or another disk

- Started: 2026-12-29 · Owner: maintainer · Roadmap items: MOV-01 to MOV-05 in the [roadmap](../roadmap.md)

## Goal and what done looks like

The user chooses plugins, gets one tidy folder with everything they need, and puts it on another computer with the
sample libraries wherever they like. Only the licences are activated again, and the program says how to free them first.
Folders can later be moved to another disk without breaking the setup or its updates.

Everything stays **experimental**, and says so, until MOV-01 has worked with a real studio.

## Facts and assumptions

- A library is a `Place` with the name `Libraries/<folder>`: files and registry paths follow it with the code that
  already served `Documents` and the others.
- On the maintainer's computer the registry of Native Instruments names about 80 libraries below one folder
  (`inventory --json`, 2026-12-29). So the user chooses a folder, also one that holds many, and not single libraries.
- The registry also names folders that are not libraries (`VSTplugins`, those of other vendors): the program lists them
  and never adds them by itself.
- Assumption: programs that keep paths in their own files or databases need to be told the new folder. Not verified.
- A junction works for folders on local disks, not for network drives. Assumption, to verify with real updaters:
  an update writes through the link, while an uninstall or a repair may remove the link or put a real folder back.
  So compatibility with every update cannot be promised, only checked afterwards.
- Licence steps: sources next to `LICENCE_MANAGERS` in `src/parameters.rs`.

## Steps

| # | Wave | Step | Status | PR/MR | Notes (what changed from the plan) |
| --- | --- | --- | --- | --- | --- |
| 1 | 1 | "Experimental" in window, terminal and manuals | done | | |
| 2 | 1 | `--plugin`, and a box for each plugin in the window | done | | files next to the plugins, and the data of the vendor, still come whole |
| 3 | 1 | `--library` and `--libraries-to`, also in the window | done | | the backup keeps where each library was |
| 4 | 1 | Licence steps in inventory, backup and window | done | | official steps not found for IK, Steinberg, Plugin Alliance, Softube, Spitfire, Splice |
| 5 | 2 | Trial with 3 or 4 vendors on a second computer or a virtual machine (MOV-01) | next | | needs the maintainer |
| 6 | 3 | Fix what the trial shows; check the free space before a restore; preview with files for each folder, programs found in libraries and registry values with paths; limit on the size of the description | | | |
| 7 | 4 | `move`: copy, compare, link in place of the original, which stays until confirmed (MOV-05) | | | needs a decision |
| 8 | 4 | `check links`: links broken or replaced by an update, with how to repair them (MOV-05) | | | read only |

## Open questions

The one of MOV-05 in the [roadmap](../roadmap.md).
