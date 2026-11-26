# Milestone 3: Editor and project format

Status: done on 2026-11-26. Every package is ticked; the check of the editor is in
`docs/acceptance/m3-editor.md`.

## Goal

The drawing becomes a project that can be edited. In the desktop application the user imports one
or more SVG files into a project, selects objects and moves, turns, resizes and mirrors them with
the mouse or with exact values in millimetres, draws rectangles, ellipses and lines, aligns objects
and snaps them to a grid and to each other, moves objects between layers, and undoes and redoes
every change. The project is saved and opened again, with the settings of its layers, and it is cut
from the project the same way as a drawing was cut in milestone 2.

## Done when

- CI proves it: undo and redo of every command and of random sequences of commands, the project
  format (a snapshot, a round trip, a refused future version), the toolpath of a transformed object,
  the toolpath of a project equal to the one of its SVG, and the smoke test of the editor through the
  DOM of the real interface, and
- the maintainer has gone through `docs/acceptance/m3-editor.md` in the application, without a
  machine.

## Decisions made for this milestone

- **The document lives in the core** (`crates/doc`), as `docs/architecture.md` says. An object is its
  original curves (a kurbo `BezPath` per path) and an affine matrix. The UI gets only what it draws.
- **Every edit is a command with an inverse.** One gesture of the mouse (a move, a turn, a resize) is
  **one step of undo**: while the mouse is down the UI draws the change on its own, and it sends the
  command when the mouse is let go.
- **The matrix is applied only for CAM, and curves are divided into segments only after it**, so
  that the tolerance of 0.01 mm holds also for an object that is made larger.
- **The order of the layers is the order of cutting.** A layer has a name, a colour and the settings
  of its cut (on or off, power, speed, passes). An imported layer with the name of an existing one
  joins it.
- **The project file** is one JSON file: `"format": "vojeto-project"`, `"version": 1`, the layers with
  their settings, and the objects with their layer, their matrix as six numbers and their curves as SVG
  path data (`BezPath::to_svg` and `from_svg` of kurbo). **The machine profile is not part of a
  project**; it stays in `vojeto.toml`. A file of a newer version is refused with a message, and nothing
  is overwritten without the user saying so.
- **The file dialogs are opened by the core** (`tauri-plugin-dialog`), so the UI still calls only
  `ui/src/lib/core.ts` and needs no package of the plugin. In a test mode the dialog is skipped and the
  path is an argument.
- **Picking an object by a click is a search through all segments** in the core. The spatial index
  (`rstar` in the list of libraries) comes only when a measurement shows that it is needed.
- Snapping and the grid are in the UI, as pure functions with tests. Aligning and distributing are
  commands of the core.

## Work packages

Tick a package when its check passes.

### P1: Document model and commands

- [x] `doc`: objects with a stable id, layers, and the commands: add objects, remove objects,
      transform objects, move objects to a layer, add, rename, remove and move a layer, change the
      settings of a layer. Each command returns its inverse.
- [x] A history with undo and redo. A new command after an undo drops what could be redone.
- Verified by: a test of every command and its inverse, and **random sequences of commands** (a
  generator of its own with a fixed seed, no new dependency): after undoing a whole sequence the
  document is exactly the one before it, and redoing it gives exactly the one after it.

### P2: Geometry

- [x] `geom`: the SVG import keeps the curves (the present `import` becomes curves plus dividing), and
      there are a transform, bounds, dividing after the transform, the shapes (rectangle, ellipse,
      line), hitting a point and a rectangle, and the computations of aligning and distributing.
- [x] `cam` takes the objects of a document, with their matrix applied.
- Verified by: tests, and **the regression snapshots of `cam` and `post` do not change** (the same
  toolpath as in milestone 2), and a curve made 10 times larger stays within 0.01 mm of its segments.

### P3: Project format

- [x] Saving, opening, the check of the version, and turning an SVG with its `operations.json` into
      a project.
- Verified by: a snapshot of a sample project (`testkit::Snapshots`, with the same protection against
  a silent update), a round trip, a refused future version, and **the toolpath of a project equal to the
  toolpath of its sample** for all five samples of `cam`.

### P4: The core in the application

- [x] The shell holds the editor (document and history). Core commands `doc.*` and `project.new`,
      `project.open`, `project.save`, `project.save_as`. A change goes to the UI as a difference (changed
      and removed objects, the layers, the revision of the document).
- [x] `cam.plan` plans the document. The revision of the document replaces the key of the SVG in the
      check that the job at the server is the one on the screen.
- [x] Unsaved work is not lost: the application asks before it closes the window or opens another
      project.
- Verified by: tests of the core commands without a window, including the dialog skipped in a test
  mode, and the check of a prepared job by the revision.

### P5: The editor in the UI

- [x] Tools: select, rectangle, ellipse, line. The frame of a selection with handles to resize and
      turn, mirroring, and a panel with X, Y, width, height and angle (with a lock of the proportion).
- [x] The panel of the layers: add, rename, order, colour, move the selected objects to a layer.
- [x] A grid, snapping to the grid and to the edges and centres of objects, rulers, aligning and
      distributing.
- [x] Keys: Ctrl+Z, Ctrl+Shift+Z, Delete, the arrows move by 1 mm and with Shift by 10 mm. Saving and
      opening. Every text goes through the translation system.
- Verified by: vitest tests of the pure modules (snapping, handles, the matrix of a gesture, keys), the
  **extended smoke test through the DOM** (import two SVG files, move an object by a value, undo, save to
  a temporary path, open it again, cut it on the fake machine), and a measurement like E1: **10,000
  paths, dragging 100 selected ones, at least 30 frames per second**.

### P6: The maintainer's check (without a machine)

- [x] Go through `docs/acceptance/m3-editor.md` in the application: a short list of steps, each with
      what to expect and room for a note.
- Verified by: the list, filled in. Done by Claude in a private Xvfb at the request of the maintainer
  (2026-11-26); ten findings, nine of them fixed.

## Suggested order

This order is a suggestion, not part of the agreed plan.

1. P1 Model and P2 Geometry (independent of each other)
2. P3 Project format
3. P4 The core in the application
4. P5 The editor in the UI
5. P6 The maintainer's check

## Out of scope

- Text (needs fonts and `rustybuzz`)
- Boolean operations and offsets, editing the nodes of a curve
- Images and engraving (milestone 4), nesting (milestone 9), DXF
- More than one open document, saving on its own, a clipboard shared with other applications
- Optimising the order of cutting

## Notes for later milestones

- The measurement of P5 (`VOJETO_MODE=bench-editor`, on the workstation of the maintainer under
  `xvfb-run`, 2026-11-26): 10,000 paths of 20 points, 100 selected and dragged, a canvas of
  1000 x 1046 px: 59.9 frames per second (the rate of the screen), p99 17 ms, the paths built in
  44 to 59 ms. On the laser computer it is not measured yet.

- The dependency to add in P4: `tauri-plugin-dialog`, approved by the maintainer on 2026-11-26; its
  licence (MIT OR Apache-2.0) and the licences of what it pulls in are checked when it is added.
  `rstar` only in P2 and only if picking is measured to be slow.
- Projects join the regression samples once the format exists (`docs/milestones/m1-foundation.md`).
- On the laser computer the application sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` on its own (NVIDIA);
  the editor must stay usable there.
