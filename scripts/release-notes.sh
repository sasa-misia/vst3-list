#!/usr/bin/env bash
# Prints the section of CHANGELOG.md for one version; fails when there is none.
set -euo pipefail
cd "$(dirname "$0")/.."

version=${1:?usage: scripts/release-notes.sh 1.2.3}
notes=$(awk -v title="## [$version]" 'index($0, "## ") == 1 { on = index($0, title) == 1; next } on' CHANGELOG.md)
if [[ -z "${notes//[[:space:]]/}" ]]; then
    echo "CHANGELOG.md has no section for $version" >&2
    exit 1
fi
printf '%s\n' "$notes"
