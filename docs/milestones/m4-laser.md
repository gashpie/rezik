# Milestone 4: Engraving and finishing the laser

## Goal

The laser becomes a machine for everyday work. The user engraves an image in shades of grey,
fills text and areas of an SVG with lines, moves the head from the application, sets the origin
of the job where the head stands, runs the outline of the job with the laser dark before cutting,
and inner shapes are cut before the ones around them, with shorter moves between shapes. For
machines with limit switches there are homing and an explanation of every alarm.

## Done when

- CI proves it: the toolpath and the G-code of rasters as snapshots, hatching, the order of
  cutting, the fake device with jogging, the origin and the outline, and a job on grbl-sim in
  absolute coordinates, and
- the maintainer has gone through `docs/acceptance/m4-laser.md` on the real laser: an image on
  wood, a filled text, jogging, the outline, the origin, and the editor on the laser computer with
  its NVIDIA card (the measurement `bench-editor`).

## Decisions made for this milestone

- **The work zero.** "Set origin" makes the place of the head the zero of the work coordinates
  (`G10 L20 P1 X0 Y0`), and a job runs in absolute coordinates (`G90`) from it. This replaces the
  decision of milestone 2 that a job starts where the head stands with relative moves. GRBL keeps
  G54 when it is switched off, so **Start is possible only after the origin was set in this
  connection**; otherwise a job could run from the zero of another day. The postprocessor changes
  from `G91` to `G90`, and the change of the G-code snapshots is announced and explained.
- **The operation of a layer** is a cut, a fill (the gap and the angle of its lines) or the
  engraving of images (lines per mm, and a mode: shades as power, a threshold, or Floyd–Steinberg
  dithering; both directions, with an overscan to gain speed outside of the image).
- **An image is an object of the document**: its pixels in shades of grey, its size in mm and a
  matrix, like curves have. In a project it is base64 in the JSON (an encoder and a decoder of our
  own, with tests, and no further library), which makes version 2 of the project format. A project
  of version 1 still opens.
- **The G-code of a raster**: a line of the image is cut into runs of equal power (`G1` with `S`),
  with `M4` so that the power follows the speed, and the overscan outside of the image has `S0`.
- **The order of cutting**: within a layer an inner closed shape comes before the one that
  contains it, and otherwise the nearest shape comes next. It is always on: there is no switch for
  the order of the drawing until somebody needs one. The change of the snapshots of the samples is
  announced and explained.
- **Homing only where it is allowed.** `$H` is sent only when the configuration of the machine says
  `homing = true` (off by default), and after a confirmation. The laser has `$22=1` and no switches,
  and `$H` drives the mill into its stops, so the application never homes on its own. It is checked
  on the fake device only.
- **Jogging** uses `$J=G91 ...`, and letting the button go cancels the move (`0x85`). **The
  outline** runs the rectangle around the job with the laser dark.

## Work packages

Tick a package when its check passes.

### P1: Images and rasters

- [x] Importing PNG and JPEG (`image`), the image object in the document, version 2 of the project
      format with base64.
- [x] CAM of a raster (the modes, the resolution, both directions, the overscan) and its G-code.
- Verified by: snapshots of the toolpath and of the G-code of small images, tests of dithering and
  of the threshold on known patterns, a project of version 1 opens, the overscan lies outside of the
  image and has `S0`, and a raster runs on grbl-sim without an error.

### P2: Filling vector shapes

- [x] Hatching of closed shapes with holes (gap, angle), and the operation "fill" of a layer.
- Verified by: the lines lie inside the shape and outside of its holes, the gap and the angle are
  exact, and a snapshot of a sample with a text as curves.

### P3: The order of cutting

- [x] Inner shapes before outer ones, then the nearest next shape.
- Verified by: an inner shape always comes before the one that contains it, the moves between
  shapes of the samples get shorter, and the announced change of the snapshots.

### P4: Origin, jogging and outline

- [x] Absolute coordinates from G54. The server and the protocol get: set origin, jog, cancel jog,
      outline, go to origin. Start only after the origin.
- [x] The fake device learns `G90` and `G91`, `G10 L20`, `$J` and `0x85`.
- Verified by: tests on the fake device (the position after a jog and after the origin, the end of
  a job at the right place, Start refused without an origin), a job and an outline on grbl-sim, and
  the G-code snapshots with `G90`.
- Done with the least of the UI that a job needs: "Set origin" in the panel of the machine, and
  Start only after it. Jogging, the outline and "go to origin" get their buttons in P6.

### P5: Homing and alarms

- [x] `$H` only with `homing = true` and a confirmation. The alarms of GRBL (`ALARM:1` to
      `ALARM:10`) explained in the UI.
- Verified by: the fake device with homing and alarms, and `$H` cannot be sent without the permission.

### P6: The UI

- [x] An image in the editor (drawn with its matrix), the operation of a layer and its settings.
- [x] The panel of the machine: jogging (steps of 0.1, 1, 10 and 50 mm, and holding the button), set
      origin, outline, go to origin, and the explanation of an alarm.
- [x] A resize snaps to the grid and to other objects (finding 7 of the check of milestone 3).
- Verified by: vitest tests of the pure modules and the extended smoke test through the DOM (import
  an image, the operations, jogging and the origin on the fake machine, a job).

### P7: The maintainer's check on the laser

- [x] Go through `docs/acceptance/m4-laser.md` on the real laser.
- Verified by: the list, filled in with what was measured.
- The list and its samples (`docs/acceptance/samples/`: an image of 40 × 20 mm, letters as curves, a long
  spiral for the pulled cable) are ready and go into the archive of `scripts/package-app.sh`. The numbers
  that the list states are held by `crates/post/tests/acceptance.rs`.

## Suggested order

This order is a suggestion, not part of the agreed plan.

1. P1 Images and rasters, P2 Filling, P3 The order of cutting (the core, independent of the machine)
2. P4 Origin, jogging and outline, then P5 Homing and alarms
3. P6 The UI
4. P7 The maintainer's check

## Out of scope

- Tracing images into vectors, text typed in the application (fonts)
- The offset of a cut (kerf), the material library (milestone 9)
- A camera, a rotary axis, more than one machine at a time

## Notes for later milestones

- The dependency to add in P1: `image` with PNG and JPEG only, approved by the maintainer on
  2026-11-26; its licence and the licences of what it pulls in are checked when it is added, and
  the core must still build for WebAssembly.
- The changes of the snapshots in P3 (the order of cutting) and P4 (`G90`) are deliberate and are
  announced when they are made.
- Left from milestone 2: a pulled cable during a job that does not fit into the machine was never
  tried on the real laser. It joins the checklist of P7.
- The check of P7 (2026-11-26, on paper): every part passed, the records are in
  `docs/acceptance/m4-laser.md`. With a pulled cable the machine burnt on for a moment, stopped and
  went dark. Three findings were fixed during the check (the speed of the editor on the laser
  computer, the import dialog, a Start button that did not say what it waited for); the ones left
  for later are listed in part 10 of the checklist.
