#!/usr/bin/env bash
# Everything that must pass before a commit: format, common mistakes, tests, licences of the crates, agent files.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
if command -v python3 > /dev/null; then
    python3 -B -m doctest scripts/licenses.py
    python3 scripts/licenses.py
    python3 scripts/agents.py check
else
    echo "python3 not found: the licences and the agent files were not checked" >&2
fi
