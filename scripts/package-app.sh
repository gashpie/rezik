#!/bin/sh
# Builds the desktop application in release mode and packs it as an archive for the systems that
# have no package of their own: with the guide, the licences, a check of the computer, an example
# configuration and the test drawings.
# Needs node and npm, a Rust toolchain, and the development packages of GTK 3 and WebKitGTK 4.1
# (on Arch and Manjaro: webkit2gtk-4.1 gtk3). Prints the path of the archive.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

(cd ui && npm ci >&2 && npm run build >&2)
cargo build --release --manifest-path ui/src-tauri/Cargo.toml >&2

name="rezik-app-$(uname -m)"
rm -rf "target/app/$name" "target/app/$name.tar.gz"
mkdir -p "target/app/$name/samples"
cp ui/src-tauri/target/release/rezik-app "target/app/$name/"
cp scripts/check-app.sh README.md LICENSE-MIT LICENSE-APACHE "target/app/$name/"
cp docs/guide.md docs/acceptance/rezik.example.toml "target/app/$name/"
# The licences of the libraries, when they were made (scripts/third-party-licenses.sh).
if [ -f THIRD-PARTY-LICENSES.txt ]; then cp THIRD-PARTY-LICENSES.txt "target/app/$name/"; fi
cp docs/acceptance/samples/* "target/app/$name/samples/"
tar -C target/app -czf "target/app/$name.tar.gz" "$name"
echo "$root/target/app/$name.tar.gz"
