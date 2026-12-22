# Contributing

## Set up

You need [Rust](https://rustup.rs) (the right version installs itself) and, on Windows, the C++ build
tools that its installer proposes.

```bash
cargo run                                   # terminal program, writes the list here
cargo run --bin vst3-list-gui                # window
bash scripts/check.sh                       # format, lints, tests, agent files: must pass
```

You changed only manuals? `python scripts/agents.py check` is enough.

No Rust on the computer? Docker is enough for the check:

```bash
docker run --rm -v "${PWD}:/project" -w /project -e CARGO_TARGET_DIR=/tmp/target rust:1.100.1-bookworm bash scripts/check.sh
```

Reading is always safe. Try `backup` and `restore` on test folders: `tests/portable_setup.rs` shows how
to build a small computer in a temporary folder.

## How to change something

1. Read [How it works](docs/how-it-works.md): it says which module does what.
2. Write a test that fails. `tests/portable_setup.rs` goes from the scan
   to the restore; the readers of metadata have their tests at the end of each file.
3. Change the code. Limits and recognition tables are all in `src/parameters.rs`.
4. Add a line to *Unreleased* in the [changelog](CHANGELOG.md), and update the guide if users see a difference.
5. Open a pull request against `main`. GitHub runs the check on Windows, macOS and Linux.

### When a plugin shows the wrong name or vendor

Run with `--format json` and look at `vendor_source`, `declared_name` and `declared_vendor`: they say what was read
and where. An engine that signs the products of others goes to `ENGINES` in `src/parameters.rs`, a template
value to `PLACEHOLDER_VENDORS`. The order of trust is in `Identity::resolve` (`src/scan.rs`).

Commits follow [Conventional Commits](https://www.conventionalcommits.org) (`feat:`, `fix:`, `docs:`…).
Rules shared with AI assistants are in [AGENTS.md](AGENTS.md); releases in [Releasing](docs/releasing.md).
