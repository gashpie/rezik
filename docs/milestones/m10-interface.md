# Milestone 10: The new interface

Status: approved by the maintainer on 2026-12-23.

## Goal

The window looks and works like a finished program: the drawing and its layers on the left, the machine on the right,
and the next step always in the same place. Today everything is in one long column, and the drawing tools are two rows of
buttons with text.

## Done when

- CI proves it: the smoke test goes through the whole work in the new window, from a drawing to a finished job on every fake
  machine, with a change of the tool, a calibration and a layout, and
- the maintainer has gone through `docs/acceptance/m10-interface.md` on the laser, the plotter and the mill, and
- Rezik 0.6.0 is released.

## Decisions made for this milestone

- **The interface stays in HTML** (Svelte in the Tauri window). Another toolkit would mean writing all of it again and solves nothing
  that hinders us. A browser client is still not planned, and nothing here stands in its way.
- **The approved design** is one window, in the pictures of `docs/design/m10/` (the maintainer's choice, 2026-12-23). They say
  what is where; a text or a size may change when the real window asks for it, a move of a whole part only after a question.

| Picture | What it shows |
| --- | --- |
| `mill-ready.png` | The mill before the start |
| `mill-running.png`, `mill-tool-change.png`, `connection-lost.png` | The right panel by the state of the machine |
| `laser-confirm.png` | The question before the start, with a machine on another computer |
| `plotter.png` | The plotter, with its corner at the right |
| `nesting.png` | Laying out, in the place of the layers |
| `small-window.png` | 1280 × 720 |
| `settings.png`, `calibration.png` | The whole window instead of a dialog |

- **The right panel follows the state:** connect, prepare, start, run, change the tool, lost. It shows what is
  needed now, and what stands in the way of the start.
- **One main button at the bottom right:** Connect, Prepare job, Start, Pause, Resume or Continue. The question before a start
  stays, in the same place, and the second click of a double click on Start does not count as the answer.
- **Stop never moves and is never covered.** It is in the bar at the bottom, also in the settings and the calibration. What
  Stop does is not changed.
- **The bar at the bottom shows the state and the position** in large digits, from the origin when it is set. For the plotter it says
  that the position is on its panel.
- **The window claims only what the program knows.** The origin and the speed of the plotter are a reminder without a tick, because
  the plotter cannot be asked. The remaining time is shown only where there is an estimate, which today is the mill.
- **Errors stand where they belong:** those of the machine in the right panel, those of the drawing over the canvas, with what to do and the
  detail of the system. None goes only to the terminal.
- **When jogging is not possible, the window says why**, also while a job is paused (put off from milestone 7).
- **Icons without a text have a name** in a tooltip and for a screen reader. Everything can be done from the keyboard; the shortcuts of
  today stay.
- **The typeface is IBM Plex Sans with its condensed cut** (OFL-1.1), packed in the application, so that the window is the same on every
  computer and needs no network. Its licence goes into `THIRD-PARTY-LICENSES.txt`. No other dependency, and no library of components.
- **One light look.** A dark one is not in this milestone; the colours are in one place, so it can be added.
- **What stays as it is:** the server, protocol 7, project format 5, toolpaths, G-code and HPGL. No regression snapshot
  may change. The logic in `ui/src/lib` stays; components are rewritten.
- **Every function of 0.5.0 stays.** The names in `data-test` stay where the thing stays, so the smoke test keeps guarding them.
- **The application works after every package**; there is no second interface beside the old one.
- **Nothing is sent to a real machine by the assistant.** The version is 0.6.0. The tag and the publishing wait for the maintainer's word.

## Work packages

Tick a package when its check passes. For each one the assistant also looks at screenshots of the real window on a virtual
screen, with the three fake machines, and compares them with the design.

### P1: The base

- [x] The colours, sizes and typeface in one file; the shared parts: a button, a field with a unit, an icon.
- Verified by: UI tests; a test that no component has a colour of its own; the licence of the typeface in the generated file.

### P2: The frame of the window

- [x] The header with the menu File, the two side panels, the bar with the state, the position and Stop.
- Verified by: UI tests of the bar for every state and kind of machine; the smoke test.

### P3: The canvas and the drawing tools

- [x] The tools at the side of the canvas, the bar of the selection (place, size, mirror, align, duplicate, delete), the grid and the snapping
      in the corner, the colours of the canvas.
- Verified by: UI tests; the smoke test; `bench-editor` still at least 30 fps.

### P4: Layers, materials and laying out

- [x] The list of layers with a line of what each does, the settings of the chosen one for each kind of machine, the materials, laying out
      in the place of the layers.
- Verified by: UI tests for the laser, the plotter and the mill; the smoke test with a material and a layout.

### P5: The machine and the job

- [x] The right panel by the state, the steps before the start, the main button, the question before the start, the progress, the change of the
      tool, errors and alarms, the reason why jogging is not possible.
- Verified by: UI tests that go through every state and check the main button and Stop; a double click on Start does not start; the
  smoke test on every fake machine.

### P6: Settings and calibration

- [x] Both over the whole window, with the bar of the machine at the bottom; the computers and their keys; materials and tools; the
      language and About. The computers and their keys stayed in the panel of the machine, where one is chosen; the
      calibration has the arrows and the origin in it, so that it need not be closed for them.
- Verified by: UI tests; the smoke test changes a setting and goes through a calibration.

### P7: The whole

- [x] The window from 960 px wide, both languages without cut texts, the keyboard, the contrast (at least 4.5:1 for text); the old styles removed.
- Verified by: a test of the contrast of the colours; screenshots of every state in both languages at 1280 × 720 and at the smallest size.

### P8: Documentation and the release prepared

- [x] The guide with the new places of things, README with a picture, CHANGELOG, architecture, the version 0.6.0, the maintainer's checklist.
- Verified by: the tests of the links and of the versions.

### P9: The maintainer's check and the release

- [ ] `docs/acceptance/m10-interface.md`: a short job on each machine in the new window; Stop, Pause and a pulled cable;
      a change of the tool; a job from another computer.
- [ ] The tag and the release.
- Verified by: the list, filled in.

## Out of scope

- A dark look, themes, panels that the user moves
- A client in a browser, a phone or a tablet
- New functions of the editor, a change of the protocol or of the file formats
- The pocket that came out too deep, the probe, a Raspberry Pi, printed circuit boards
