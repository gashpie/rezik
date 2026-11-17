# E2: Core in WebAssembly

Status: done on 2026-11-17. The editor's geometry and CAM build for WebAssembly, with Clipper2 as
the one exception. CAM runs in the browser client.

## Questions

- **A.** Do the document model and the geometry the editor needs compile to WebAssembly? If not,
  choose a different geometry library.
- **B.** Does CAM compile to WebAssembly as well? If not, the server computes CAM for the
  browser client.

The crates `geom`, `doc` and `cam` are still empty, so what is tested are the libraries the plan
counts on, and of our own crates `toolpath`. "Compiles" means more than a finished build: the
module has to run in Node and give the same numbers as the native build.

## What was tested

`experiments/e2-wasm/` is a Cargo workspace of its own (nothing in it reaches the core), with one
probe per group of libraries. Each probe computes a few numbers, natively and as a module of
`wasm32-unknown-unknown`, and `run.sh` compares them (`run.mjs`, tolerance 1e-9). Run it with
`experiments/e2-wasm/run.sh`; it needs the target `wasm32-unknown-unknown` (Arch: `rust-wasm`),
`node`, `wasm-bindgen` of the version that the crate is pinned to (0.2.128), and for Clipper2 the
WASI sysroot (Arch: `wasi-libc wasi-libc++ wasi-compiler-rt`). The raw output of the run is in
`e2-wasm-run.txt`.

| Probe | Libraries | Question | What it computes |
| --- | --- | --- | --- |
| `probe-geometry` | kurbo, rstar, cavalier_contours, i_overlay, our `toolpath` | A | length of a Bézier curve, points found by an R-tree, area after the offset of a square with rounded corners, area of a union of two squares, a toolpath saved and loaded |
| `probe-clipper2` | clipper2 (wraps the C++ Clipper2) | A | area of a union, area after an offset with mitre joins |
| `probe-cam` | sparrow, jagua-rs, cavalier_contours, `toolpath` | B | nesting of 7 parts in a strip (2 s exploration and 1 s compression, one worker), the offset of a tool path, a toolpath saved and loaded |
| `probe-import` | usvg, dxf, rustybuzz | informative | build only (and a small native run) |

The native numbers come from analytical tests (the union of two squares is 175 mm2, a square of 10
mm moved outwards by 1 mm is 100 + 40 + pi mm2, and so on), so they are right and not just equal.

## Result

| Probe | Builds | Runs in Node | Numbers | Size |
| --- | --- | --- | --- | --- |
| `probe-geometry` | yes, as it comes | on its own, no imports | identical to the last digit | 520 kB |
| `probe-clipper2` | **only with a special setup** (below) | **only with a WASI shim**, 7 imports | identical | 165 kB |
| `probe-cam` | yes | through the glue code of `wasm-bindgen` | identical; the nesting is valid in both | 1,377 kB |
| `probe-import` | yes, with `uuid` feature `js` | not run | not compared | 4,071 kB |

(Sizes are of unoptimised release builds, without `wasm-opt`.)

### A: document model and geometry

- **kurbo, rstar, cavalier_contours, i_overlay and our `toolpath`** build for WebAssembly as they
  are, need no imports, and give identical numbers. The core crates `geom`, `doc`, `cam` and
  `toolpath` build for `wasm32-unknown-unknown` too (a new CI job checks it).
- **Clipper2 does not work in a browser in practice.**
  - Plain build: fails, there is no C++ standard library for `wasm32-unknown-unknown`
    (`'cstdint' file not found`).
  - It builds only with the C++ sysroot of WASI (libc++ and wasi-libc), a forced
    `-include iterator` (the vendored C++ no longer finds `std::back_inserter` with a current libc++)
    and extra link arguments, which is what the crate's own `scripts/wasm-check.sh` does with the
    WASI SDK, and more.
  - Then the module imports seven WASI functions (`fd_write`, `clock_time_get`, `proc_exit`, ...).
    With the WASI shim of Node it gives the right numbers, but a browser has no WASI, so it would
    need a shim, and every developer and every CI job would need the WASI sysroot.
  - By the rule fixed before the experiment (it must run without WASI imports) this is a "no".

### B: CAM

- **Nesting with sparrow and jagua-rs builds and runs** in WebAssembly, on one thread: sparrow
  has a `wasm32` path with no thread pool. It places all 7 parts in a strip of 42.36 mm in both
  builds (the minimum possible is 31.7 mm). Time-limited run of 3 s: 3.3 s natively, 3.1 s in Node.
  The numbers of an optimisation under a time limit are not the same bit for bit, so only its
  validity is compared.
- It needs the **glue code of `wasm-bindgen`** (jagua-rs reads the clock through the browser,
  `getrandom` has its `wasm_js` backend). The crate `wasm-bindgen` has to have exactly the version
  of the tool: `jagua-rs` pulls the newest, so `Cargo.lock` of the experiment pins 0.2.128 and
  `js-sys` 0.3.105.
- The offset of a tool path (cavalier_contours) and the toolpath crate give identical numbers.

### Import (informative)

usvg, dxf and rustybuzz build. `dxf` needs the feature `js` of `uuid` for randomness. The result
is 4 MB, mostly usvg with its text support, which has to be looked at before the client is built.

## Decision

- **CAM runs in WebAssembly in the browser client.** The server can still compute it. The open
  decision in `architecture.md` is closed, and the estimates of milestones 3 and 8 do not need
  to be recalculated.
- **Clipper2 is dropped for the client** (answer A: choose a different geometry library). The
  editor uses `cavalier_contours` (polylines with arcs; its offset was tested), `i_overlay` (polygon
  booleans; the union was tested), `kurbo` (curves) and `rstar` (spatial index). The list in `architecture.md` is updated.
  **Not yet checked:** that these cover everything that Clipper2 would do for the CAM operations,
  such as the offset of polygons with holes and with a mitre join, or simplification. That has to
  be shown in milestone 2 and 3 with real operations, and until then the server can use Clipper2
  natively if something is missing.
- The licence of sparrow is MIT, not MPL-2.0 as the plan said (`LICENSE` and `Cargo.toml`);
  jagua-rs is MPL-2.0.

## Limits of this experiment

Node, not a browser (the clock and random numbers go through the same browser functions, but this
was not run in WebKit). A single machine. Small inputs: a nesting of 7 parts says that it works, not
how fast it is for 200 parts, and with one thread. The tool operations of the laser, plotter and
mill do not exist yet. No `wasm-opt`, and so no real bundle size.
