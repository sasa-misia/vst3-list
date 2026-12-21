# AGENTS.md

Instructions for AI agents (and humans) working on this repository — the single source; other
agent files only point here. Rules, not a manual: details are one link away. When a rule is in
the way of the user's request, ask.

## What this project is

Lists the installed VST plugins by reading the metadata inside them, and helps carrying them to another computer. For music producers, as a window and a terminal program on Windows, macOS and Linux.

Read first: [README.md](README.md), [docs/README.md](docs/README.md).

## Commands

```bash
cargo run                          # terminal program, writes the list here
cargo run --bin vst3-list-gui      # window
bash scripts/check.sh              # format + lints + tests + agent files
bash scripts/package.sh SYSTEM     # files of a release, in dist/
```

Check what the change can break, no more:

- Only manuals (`*.md`, `LICENSE`): `agents check`, a few seconds. No build, no tests.
- While working: only the tests of the part you touch, such as `cargo test --test portable_setup`.
- Before committing anything else: `bash scripts/check.sh`, once. If it grows beyond a minute or two, choose the
  affected tests here and leave the whole suite to GitHub and to releases.

Gate the commit on the exit status, never on piped output. `agents <cmd>` means `python scripts/agents.py <cmd>`.

## Pillars (never weakened; changed only by the maintainer)

1. **Never invent; state assumptions.** Missing data stays missing (never a silent default);
   missing or invalid is an issue, never "ok". Derived values only from an authoritative source,
   and labelled. Every assumption is stated — in the code where the rule lives, where the value
   is consumed, in the pull request and in replies. Read what inputs say, not what producers
   usually write. Errors are never swallowed: they reach the caller with their context.
2. **One consistent, clean, intuitive interface** on every surface (window, command-line options and output, Excel, web page, CSV and JSON files, backup format): one concept,
   one name, one representation everywhere, from shared registries and reusable building
   blocks. Every output is built from the tables of `src/export/mod.rs`; notes come from `Issue::text`, the window and the terminal share the same functions.
3. **Reuse and extend the shared code; no redundancy, no dead branches.** Look up the
   [code map](docs/codemap.md) and `agents codemap` before writing a helper; extend or update the
   existing one, never a near-copy. Code left unused by a change is removed in the same change.
   One concept, one definition: one domain model and logic, one name, one representation, one
   [glossary](docs/glossary.md) entry, added in the same pull request. Tunable values and recognition tables live in `src/parameters.rs`, each with its reason.
4. **Modern standard practice; elegant, efficient code.** Rust 2024, `unsafe` only to map files in memory, clippy without warnings. Tests first
   for behaviour changes; the simplest design that fits; small focused files (≈ 200–400 lines,
   800 max); immutable updates; no needless work; comments say _why_; conventional commits.
5. **Robust, secure, fast, clean, scalable.** Validate at boundaries; never execute untrusted
   input; no secrets in code or logs; measure hot paths before and after on realistic inputs;
   layers with one direction of dependency. Plugins are read in parallel and only where the metadata is, never copied to memory whole. Metadata is read only in `src/metadata/`, with size limits: a broken file gives a note, never a crash.

## Product rules (do not break)

1. By default the program only reads. Backup and restore start only on request and after a preview (`--apply`).
2. A restore never replaces a file or a registry value (`src/restore.rs`), and never writes outside the known
   folders and vendor keys (`Places::vendor_folder`, `registry::is_allowed`): a backup may have been edited.
3. A plugin is never loaded or run: its file is only read (`src/metadata/`).
4. The type is never guessed from the name; the vendor shown says where it was read (`Source`).
5. Licences are not transferred: the user signs in again. The inventory names the managers.
6. The programs are single files that need nothing installed (`scripts/package.sh`).

## Engineering conventions

- English everywhere (code, user-facing text, docs, commits).
- Every source file starts with one sentence saying what it is for (feeds the code map).
- `src/lib.rs` and its modules know nothing of the terminal or the window.
- Text from plugins is untrusted: escaped in the web page, never a formula in Excel or CSV.
- Test backup and restore on temporary folders, never on real plugin folders.
- Docs, plans and changelogs change in the same pull request as the behaviour they describe
  ([process](docs/agents/process.md)).

## How work flows

- Finished work goes to a pull request on GitHub; the maintainer reviews and merges. Never push to `main`. Steps: the `ship-change` skill.
- Fix the class, not the instance: a reported bug that reveals a class of problems is fixed,
  and tested, for the whole class; the pull request names the class.
- Other repositories and outward actions (issues, comments, messages, deploys elsewhere,
  repository settings) are off-limits without explicit consent; problems found in dependencies
  go to [known issues](docs/known-issues.md).
- Parallel sessions: one task = one worktree + one branch + one pull request; the board
  `.agents/board/` of the main checkout says who owns what — read it before starting
  ([parallel work](docs/agents/parallel-work.md)). Sibling branches are checked against each
  other for conflicts before they are reported ready.
- At the end of each task, the `retrospective` skill (usually: nothing to change). Workflow
  changes go through `evolve-workflow`: [lessons](docs/agents/lessons.md),
  [workflow changelog](docs/agents/workflow-changelog.md).

## Domain peculiarities

- Sampler engines (Maize…) declare their own name in the products of others: `ENGINES` in `src/parameters.rs`.
- The digital signature often names a person, so it is the last choice for the vendor.
- Some protected plugins have export tables that ordinary readers refuse: `src/metadata/pe.rs` has its own reader.
- `unsafe` is denied, with one exception in the code that maps files in memory.

## Where to find what

| Need                                                  | Where                                                |
| ----------------------------------------------------- | ---------------------------------------------------- |
| Find a doc                                            | [docs/README.md](docs/README.md)                     |
| Reuse code, hot-spot files                            | [docs/codemap.md](docs/codemap.md), `agents codemap` |
| What a word means; add a concept                      | [docs/glossary.md](docs/glossary.md)                 |
| Why something was decided                             | [docs/decisions/](docs/decisions/README.md)          |
| What is done, next, open                              | [docs/roadmap.md](docs/roadmap.md)                   |
| Review a change against pillars and product rules     | `change-reviewer` agent                              |
| Ship a change (pull request, cleanup, deploy)         | `ship-change` skill                                  |
| Look back at the end of a task                        | `retrospective` skill                                |
| Record a lesson, add an agent or skill, change a rule | `evolve-workflow` skill                              |
| Modules and decisions                                 | [docs/how-it-works.md](docs/how-it-works.md)         |
| What can be carried to another computer               | [docs/portability.md](docs/portability.md)           |
| What users read                                       | [docs/user-guide.md](docs/user-guide.md)             |
| Read a new kind of metadata                           | `add-input-format` skill                             |
| Review backup, restore, registry, metadata readers    | `security-reviewer` agent                            |

Agents and skills live in `.agents/` (neutral source); harness folders are generated from it
by `agents sync` — edit the source, never the generated copy.
