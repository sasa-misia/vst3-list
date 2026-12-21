---
name: add-input-format
description: Checklist for reading something new from an external input — a new file format, a new field or record type, a new API payload, a new version of a producer — with facts first, tests on real samples, nothing invented, explicit provenance, units converted once, version differences fixed centrally and covered by a version-matrix test, docs and version bump. Use whenever a change adds or changes what the project reads from files, requests or other systems, or when a producer's new version reads differently.
---

<!-- generated from .agents/skills/add-input-format/SKILL.md — edit the source, then run sync -->

# Reading a new input, or a new field from one

## 1. Find the facts first

- What does the producer write, in which unit and format, and is each value from the user, a
  constant of the producer, or computed? Look in the docs that describe the producer; if the
  answer is not there, research it before writing code and record what you found.
- Inputs get edited by hand: parse what the input says (any order, spacing, optional fields), not
  what the producer usually writes.
- Take a real sample and note at least one concrete value to test against.

## 2. Test first

- One test on a real sample value (behaviour) and synthetic inputs for edge cases: missing field,
  unknown unit, malformed line, duplicate key, hostile key (`__proto__`, path separators), huge
  input. Run it and see it fail for the right reason.

## 3. Implement

- Reuse the shared helpers named in `docs/codemap.md` (size limits, name comparison,
  provenance notes, comparison) — extend them rather than writing new ones.
- Convert to the project's canonical units once, at the boundary.
- A value that is not in the input stays **absent**; a record that cannot be read becomes a
  visible note, never a silent skip. Values the code derives or classifies are labelled as such.

## 4. A new version of the producer

- Once one difference between two versions appears, check **every level** of the format in
  both samples (for spreadsheet exports: sheet and column names, units, cell types, value
  formats, empty vs 0). List each difference before fixing any; fix the class, not the case
  reported.
- Fix centrally: the format's alias table (one per format: names and columns per version) and
  one strict cell or value reader; never a per-call-site workaround.
- Add the version's sample to the **version-matrix test**: every reader on every version's
  sample, failing on content lost or rows skipped without a listed reason.

## 5. Version, docs, review

- Add a line to `CHANGELOG.md` when users see a difference.
- A new concept read from the input gets its `docs/glossary.md` entry; a limit or tolerance the
  reader needs goes to the parameters module with its source.
- Update the format's doc page and `docs/known-issues.md` if the input shows a producer bug.
- Run `change-reviewer` and `security-reviewer` on the diff; `agents check` if docs changed.
