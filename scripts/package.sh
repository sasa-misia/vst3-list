#!/usr/bin/env bash
# Builds the two programs for one system and leaves the files to publish in dist/.
# usage: scripts/package.sh windows-x64 | linux-x64 | linux-arm64 | macos
set -euo pipefail
cd "$(dirname "$0")/.."

system=${1:?usage: scripts/package.sh windows-x64|linux-x64|linux-arm64|macos}
name=$(sed -n 's/^name = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
target_dir=${CARGO_TARGET_DIR:-target}
mkdir -p "$target_dir"
target_dir=$(cd "$target_dir" && pwd)
label="$version-$system"
mkdir -p dist

# the licences of the crates and of the fonts inside the programs must go with them
notices=THIRD_PARTY_LICENSES.txt
python3 scripts/licenses.py "$target_dir/$notices"

build() { # target, program
    rustup target add "$1"
    cargo build --release --locked --target "$1" --bin "$2"
}

# one archive, because a file downloaded alone loses the permission to run
archive() { # programs
    tar -czf "dist/$name-$label.tar.gz" "$@" -C "$target_dir" "$notices"
}

case "$system" in
    windows-x64)
        # Microsoft's tools in the pipeline, the GNU ones when building on Linux; both link the C
        # library inside the program, so nothing has to be installed
        if [[ "${OS:-}" == Windows_NT ]]; then
            target=x86_64-pc-windows-msvc
            export RUSTFLAGS="-C target-feature=+crt-static"
        else
            target=x86_64-pc-windows-gnu
        fi
        for program in "$name" "$name-gui"; do
            build "$target" "$program"
            cp "$target_dir/$target/release/$program.exe" "dist/$program-$label.exe"
        done
        cp "$target_dir/$notices" dist/
        ;;
    linux-x64 | linux-arm64)
        machine=x86_64
        if [[ "$system" == linux-arm64 ]]; then machine=aarch64; fi
        # the command works on every distribution; the window needs the graphics libraries of the desktop
        build "$machine-unknown-linux-musl" "$name"
        build "$machine-unknown-linux-gnu" "$name-gui"
        archive -C "$target_dir/$machine-unknown-linux-musl/release" "$name" \
            -C "$target_dir/$machine-unknown-linux-gnu/release" "$name-gui"
        ;;
    macos)
        folder=$(mktemp -d)
        app="$folder/$name.app/Contents"
        mkdir -p "$app/MacOS" "$app/Resources"
        cp "assets/$name.icns" "$app/Resources/"
        # one program for both Apple Silicon and Intel
        for program in "$name" "$name-gui"; do
            build aarch64-apple-darwin "$program"
            build x86_64-apple-darwin "$program"
            lipo -create -output "$folder/$program" \
                "$target_dir/aarch64-apple-darwin/release/$program" "$target_dir/x86_64-apple-darwin/release/$program"
        done
        mv "$folder/$name-gui" "$app/MacOS/"
        cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>$name-gui</string>
<key>CFBundleIconFile</key><string>$name</string>
<key>CFBundleIdentifier</key><string>io.github.sasa-misia.$name</string>
<key>CFBundleName</key><string>$name</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
        # a signature made on the spot: without any, Apple Silicon refuses to start a program
        codesign --force --sign - "$folder/$name"
        codesign --force --sign - "$folder/$name.app"
        archive -C "$folder" "$name" "$name.app"
        ;;
    *)
        echo "unknown system: $system" >&2
        exit 1
        ;;
esac
ls -l dist
