#!/bin/sh
# Experiment E2: builds every probe natively and for WebAssembly, runs the modules in Node
# and compares the numbers with the native ones. Needs the target wasm32-unknown-unknown
# (Arch: rust-wasm), wasm-bindgen of the same version as the crate (see probe-cam), node,
# and for Clipper2 the WASI sysroot (Arch: wasi-libc wasi-libc++ wasi-compiler-rt).
set -u
cd "$(dirname "$0")"

TARGET=wasm32-unknown-unknown
OUT=target/e2-results
WASM=target/$TARGET/release
mkdir -p "$OUT"
summary=""
add() { summary="$summary
$1"; }

echo "== native numbers"
for p in geometry clipper2 cam; do
	cargo run -q --release -p "probe-$p" --example native > "$OUT/native-$p.txt" || echo "native $p FAILED"
done

echo "== probe-geometry (kurbo, rstar, cavalier_contours, i_overlay, toolpath)"
if cargo build -q --release --target $TARGET -p probe-geometry; then
	node run.mjs probe-geometry $WASM/probe_geometry.wasm "$OUT/native-geometry.txt"
	add "probe-geometry  builds, runs on its own: exit $?"
else
	add "probe-geometry  does not build"
fi

echo "== probe-clipper2, plain, as it comes"
if cargo build -q --release --target $TARGET -p probe-clipper2 2> "$OUT/clipper2-plain.txt"; then
	add "probe-clipper2  plain build: ok"
else
	grep -m1 "fatal error\|error:" "$OUT/clipper2-plain.txt" | cut -c1-200
	add "probe-clipper2  plain build: fails ($(grep -m1 -o "'[a-z_]*' file not found" "$OUT/clipper2-plain.txt"))"
fi

echo "== probe-clipper2 with the WASI sysroot, libc++ and a forced include (what its own script does, and more)"
SYSROOT=/usr/share/wasi-sysroot
if env CC=clang CXX=clang++ AR=llvm-ar CXXSTDLIB=c++ \
	CFLAGS_wasm32_unknown_unknown="--target=wasm32-wasip1 --sysroot=$SYSROOT" \
	CXXFLAGS_wasm32_unknown_unknown="--target=wasm32-wasip1 --sysroot=$SYSROOT -include iterator" \
	RUSTFLAGS="-C link-arg=-L$SYSROOT/lib/wasm32-wasip1 -C link-arg=-lc++abi -C link-arg=-lc" \
	cargo build -q --release --target $TARGET -p probe-clipper2; then
	node run.mjs probe-clipper2 $WASM/probe_clipper2.wasm "$OUT/native-clipper2.txt"
	code=$?
	add "probe-clipper2  builds only with that setup, exit $code (4 = runs only with a WASI shim)"
else
	add "probe-clipper2  does not build even with that setup"
fi

echo "== probe-cam (sparrow, jagua-rs, cavalier_contours, toolpath) through wasm-bindgen"
if cargo build -q --release --target $TARGET -p probe-cam; then
	rm -rf target/glue
	wasm-bindgen --target nodejs --out-dir target/glue $WASM/probe_cam.wasm
	node run.mjs probe-cam target/glue/probe_cam_bg.wasm "$OUT/native-cam.txt" target/glue/probe_cam.js
	add "probe-cam       builds, runs through wasm-bindgen glue: exit $?"
else
	add "probe-cam       does not build"
fi

echo "== probe-import (usvg, dxf, rustybuzz), build only"
if cargo build -q --release --target $TARGET -p probe-import; then
	add "probe-import    builds ($(($(wc -c < $WASM/probe_import.wasm) / 1024)) kB)"
else
	add "probe-import    does not build"
fi

echo
echo "== summary (exit 0 = the numbers are the same)$summary"
