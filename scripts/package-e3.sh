#!/bin/sh
# Builds a static x86-64 Linux binary of the E3 test and packs it with run-e3.sh.
# Needs the x86_64-unknown-linux-musl target. Prints the path of the archive.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

cargo build --release --target x86_64-unknown-linux-musl -p machine --example stream_test >&2
rm -rf target/e3
mkdir -p target/e3/vojeto-e3
cp target/x86_64-unknown-linux-musl/release/examples/stream_test target/e3/vojeto-e3/
cp scripts/run-e3.sh target/e3/vojeto-e3/
tar -C target/e3 -czf target/e3/vojeto-e3-x86_64.tar.gz vojeto-e3
echo "$root/target/e3/vojeto-e3-x86_64.tar.gz"
