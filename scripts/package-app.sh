#!/bin/sh
# Builds the desktop application in release mode and packs it with what the first test on the laser
# needs: the checks of the computer, an example configuration, the checklist and the test drawings.
# Needs node and npm, a Rust toolchain, and the development packages of GTK 3 and WebKitGTK 4.1
# (on Arch and Manjaro: webkit2gtk-4.1 gtk3). Prints the path of the archive.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

(cd ui && npm ci >&2 && npm run build >&2)
cargo build --release --manifest-path ui/src-tauri/Cargo.toml >&2

name="vojeto-app-$(uname -m)"
rm -rf "target/app/$name" "target/app/$name.tar.gz"
mkdir -p "target/app/$name/samples"
cp ui/src-tauri/target/release/vojeto-app "target/app/$name/"
cp scripts/check-app.sh "target/app/$name/"
cp docs/acceptance/vojeto.example.toml docs/acceptance/m2-first-cut.md docs/acceptance/m4-laser.md "target/app/$name/"
cp docs/acceptance/samples/* "target/app/$name/samples/"
tar -C target/app -czf "target/app/$name.tar.gz" "$name"
echo "$root/target/app/$name.tar.gz"
