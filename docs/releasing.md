# Releasing

Versions follow [semantic versioning](https://semver.org): patch for fixes, minor for new features,
major when users must relearn something. Executables are never committed: `target/` holds what Cargo
builds, `dist/` the files ready to publish, and git ignores both.

## Before

1. Set the version in `Cargo.toml` and run `cargo check`, which updates `Cargo.lock`.
2. In `CHANGELOG.md` move *Unreleased* under `## [X.Y.Z] - YYYY-MM-DD`: it becomes the text of the release.
3. Merge the pull request.

## Way 1: GitHub builds everything

```bash
git switch main && git pull
git tag v2.0.0
git push origin v2.0.0
```

The [release workflow](../.github/workflows/release.yml) checks that the versions agree, builds for
Windows, macOS (Apple Silicon and Intel) and Linux (x64 and arm64), and publishes the files with
their checksums and a proof of origin.

## Way 2: your computer builds Windows and Linux

It needs only Docker:

```bash
rm -rf dist    # or the files of the last release would be published again
docker build -f docker/release.Dockerfile --output dist .
bash scripts/release-notes.sh 2.0.0 > dist/notes.md
gh release create v2.0.0 dist/*.exe dist/*.tar.gz dist/SHA256SUMS --target main --title v2.0.0 --notes-file dist/notes.md
```

The workflow sees that the release already exists and builds nothing. macOS programs can be built
only on a Mac (`bash scripts/package.sh macos`) or by GitHub.

## Files

| File | For |
| --- | --- |
| `vst3-list-X.Y.Z-windows-x64.exe`, `vst3-list-gui-X.Y.Z-windows-x64.exe` | Windows, terminal and window |
| `vst3-list-X.Y.Z-macos.tar.gz` | macOS 11 or later: the terminal program and the app |
| `vst3-list-X.Y.Z-linux-x64.tar.gz`, `…-linux-arm64.tar.gz` | Linux, terminal and window |
| `SHA256SUMS` | Checksums of all of them |
