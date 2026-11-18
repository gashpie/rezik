# Milestone 1: Foundation

Estimate: 3 to 5 weeks.

Status: done on 2026-11-18. Every package and experiment is ticked, and the conclusions are in
`docs/experiments/`. The next milestone is `m2-first-cut.md`.

## Goal

Answer three technical unknowns and build the skeleton every later milestone
stands on. No real job is cut in this milestone.

## Done when

- all three experiments have a written conclusion in `docs/experiments/`, and
- an automated test sends a sample G-code file to the fake GRBL device.

## First step (maintainer, on real hardware)

- [x] Run `$I` and `$$` on the laser and on the mill. Save the exact GRBL version
      and the settings of both machines to `docs/machines/`.

The fake device and the streaming experiment are built from these values, so
this comes before everything else.

## Experiments

Each experiment is a short trial with a written conclusion, because its result
can change the design. The conclusion states the question, what was measured,
the result and the decision that follows.

### E1: Canvas in Tauri on Linux

- [x] Question: does WebKitGTK draw 10,000 paths while panning at 30 frames per second or more?
- Pass: 30 fps or more while panning and zooming on the maintainer's machine.
- If it fails: the browser becomes the main client and Tauri only starts the server.
- Result: passed, `Path2D` per layer keeps 60 fps, Tauri stays the main client.
- Conclusion: `docs/experiments/e1-canvas.md`

### E2: Core in WebAssembly

Two separate questions:

- [x] Do the document model and the geometry the editor needs compile to WebAssembly?
- [x] Does CAM compile to WebAssembly as well?
- If the first fails: choose a different geometry library.
- If only the second fails: the server computes CAM for the browser client.
- Result: yes for both, except Clipper2 (it needs WASI at run time), so the client uses
  cavalier_contours and i_overlay instead. CAM runs in the browser client.
- Conclusion: `docs/experiments/e2-wasm.md`

### E3: Streaming to GRBL 1.1

- [x] Question: does character-counting streaming keep the buffer full without errors during a long engraving?
- The test program is written and checked against the fake device first. The run
  on the real laser is done by the maintainer.
- If it fails: synchronous mode becomes the default.
- Result: passed on the real laser, character counting stays the default.
- Conclusion: `docs/experiments/e3-streaming.md`

## Work packages

Tick a package when its check passes.

### P1: Workspace and CI

- [x] Cargo workspace with the core crates (see `docs/architecture.md`).
- [x] CI builds for Linux x86, Linux ARM and Windows.
- Verified by: every commit passes build and tests in CI.

### P2: Toolpath format

- [x] Common format of moves with Z axis, power and tool.
- [x] Raster line primitive with an array of power values, for image engraving.
- Verified by: unit tests, including a save and load round trip.
- Verified by: an image of 100 by 100 mm at a 0.1 mm step takes a few megabytes at most.

### P3: Fake GRBL 1.1 device

- [x] A program that answers like GRBL 1.1, based on the values from the first step.
- [x] It can fail on purpose: errors, dropped connection, slow responses.
- Verified by: streaming tests run without a machine.

### P4: Classic GRBL simulator

- [x] grbl-sim built and reachable through a virtual serial port.
- If it cannot be built, this package is dropped. Record that in this file.
- Verified by: a test sends a whole job from start to end.

### P5: Toolpath regression tests

- [x] Sample SVG files with operation parameters and their expected output.
- Project files join the samples from milestone 3, when the project format exists.
- Verified by: a change in output fails in CI.

### P6: Client skeleton

- [x] Tauri window with Svelte.
- [x] The UI calls the core through one layer. Behind that layer can be Tauri or WebAssembly.
- [x] All UI texts go through the translation system. Source strings are English.
- Verified by: a command sent from the UI returns an answer from the core.

## Suggested order

This order is a suggestion, not part of the agreed plan.

1. First step on real hardware
2. P1 Workspace and CI
3. P2 Toolpath format
4. P3 Fake GRBL device, then P4 simulator
5. E3 Streaming
6. P6 Client skeleton, then E1 Canvas
7. E2 WebAssembly
8. P5 Regression tests

## Out of scope

- SVG import beyond what the regression samples need
- Any CAM operation other than what a regression sample needs
- The server protocol and the GRBL driver (milestone 2)
- The editor (milestone 3)

## Notes for later milestones

- If E1 or E2 fails, the estimates of milestones 3 and 8 must be recalculated.
- The protocol between UI and server starts in milestone 2, not here.
