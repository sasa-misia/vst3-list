# 0002 — Licences of the crates: our own script instead of cargo-about

- Status: Accepted
- Date: 2026-12-22
- Decided by: proposed by an agent, accepted by the maintainer with the merge

## Context

The programs contain hundreds of crates and the fonts of egui. Their licences (MIT, BSD, Apache, ISC, OFL…) ask that
the notices go with the executables. About forty crates, egui and objc2 among them, are published without any
licence text. Both were tried on the `Cargo.lock` of vst3-list 2.1.0.

## Decision

`scripts/licenses.py`, Python standard library only, reads `cargo metadata`, stops on a licence outside its list and
collects every licence file of the crates into `THIRD_PARTY_LICENSES.txt`. The texts that crates forgot are in
`licenses/`, copied from their repositories. The file is made at each release and never committed.

## Consequences

- A crate without its text stops the check: nothing is published with a missing notice.
- `package.sh` needs Python 3, already used by `scripts/agents.py`.
- The script believes the licence a crate declares ([known issues](../known-issues.md), DEP-01).
- It covers crates and their fonts. The notices of the Rust standard library, musl and the MinGW runtime are not
  included.

## Alternatives considered

- **`cargo-about` 0.9.3**: for the crates without a text it writes, without a warning, the model with
  `Copyright (c) <year> <copyright holders>`: the notice of nobody. It also left out the licence of the Hack font.
  Each case can be corrected by hand in its settings, after finding it. It is one more program to install on every system:
  98 seconds to compile.
- **The generated file in git**: half a megabyte that changes with every update and can fall behind `Cargo.lock`.
