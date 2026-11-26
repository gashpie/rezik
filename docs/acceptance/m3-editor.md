# Milestone 3 acceptance: the editor and the project format

Done by the maintainer in the application, without a machine. Each step says what to do and what
to expect; write anything that is not as expected, or that is awkward to use, in its `Note`. The
milestone is done when every step is as expected or its note is turned into a task.

| | |
| --- | --- |
| Date | 2026-11-26 |
| Commit | `b97c493`, and the fixes of the findings after it |
| Computer (and graphics card, if it is not this workstation) | the workstation of the maintainer (AMD), in a private Xvfb with the window manager xfwm4, driven with `xdotool` and checked on screenshots |

Done by Claude at the request of the maintainer, who asked for it to be done without him. The native
dialogs of GTK (import, open, save, the question about unsaved work) were used as a user would; the
colour dialog of a layer was not tried. Not checked: Wayland, and the laser computer with its NVIDIA card.

## 1. Start

**Do** Build and start the application: `cd ui && npm ci && npm run build && cd .. && cargo run --manifest-path ui/src-tauri/Cargo.toml`.
To try a job at the end without a machine, put `fake = true` in the configuration (`vojeto.toml`, see
`docs/acceptance/vojeto.example.toml`).
**Expect** The window of Vojeto with the title "New project", the toolbar, an empty canvas with rulers and a
grid, and the panels Selection, Layers, Machine and Job.

Note: as expected. Finding 1: at the size of the window then (1000 x 700) the toolbar took three rows
and the canvas half of the width; fixed (1280 x 820, a wider side panel).

## 2. Importing drawings

**Do** Import `docs/acceptance/samples/orientation.svg`, then `docs/acceptance/samples/rectangle-100x50.svg`.
**Expect** Both drawings in the canvas, the layers `orientation` and `rectangle`, each in its own colour and
switched off (grey). Each import is selected when it comes in. The title has a `*`. Undo takes away the second
import as one step, Redo brings it back.

Note: as expected. Finding 2: a row of the panel of the layers fell apart into two lines (a cell of the
table had `display: flex`); fixed. Finding 3: after the second import the view did not show it; fixed, an
import, an open and a new project now show the whole drawing.

## 3. Selecting

**Do** Click an object; Shift+click another one; click on nothing; drag a frame around both from an empty
place; Ctrl+A; Escape.
**Expect** A click selects the object on top (also a click inside a closed shape), Shift adds and takes away,
a click on nothing clears the selection, the frame selects only what lies wholly inside it, Ctrl+A selects all,
Escape selects nothing. The panel Selection shows X, Y, W, H and the number selected.

Note: as expected after two fixes. Finding 4: a click on a line under a larger closed shape picked the shape,
so the F under the rectangle could not be picked; fixed in the core, an outline wins over an inside (test in
`crates/doc/tests/geometry.rs`). Finding 5: after a quick click the object followed the mouse with no button
down, because the drag started when the core answered, after the release; fixed, and the smoke test now does
a quick click.

## 4. Moving

**Do** Drag a selected object near the edge or the centre of another one; move it with the arrow keys and with
Shift and an arrow; type a value in X and in Y.
**Expect** While dragging, the object snaps to edges and centres (a magenta guide shows it) and to the grid when
Snap is on; one drag is one step of Undo. An arrow moves by 1 mm, with Shift by 10 mm. A value of X or Y puts the
top-left corner of the selection there, in mm from the origin (the cross).

Note: as expected: the drag snapped to the centre of the rectangle with a guide, the arrows moved by 1 and
10 mm, X and Y from the panel, one drag one step of Undo.

## 5. Size, mirror and turn

**Do** Drag a corner handle, an edge handle, and a corner with Shift; type W with "Keep the ratio" on and off;
press the two Mirror buttons; drag the round handle above the frame, also with Shift; type an angle.
**Expect** The opposite corner or edge stays where it is; Shift and "Keep the ratio" keep the proportion; going past
the opposite side mirrors; the round handle turns about the centre, with Shift in steps of 15 degrees; the angle field
turns to that angle. A curve stays smooth at any size (the cut is divided after the size is set).

Note: as expected. Finding 6: the dashed frame lay on the edges of the objects and hid their outlines there;
fixed, it is 4 px outside. Finding 7 (not fixed): a resize does not snap to the grid or to other objects, only a
move and drawing do; for later.

## 6. Shapes, grid and rulers

**Do** Choose the active layer (the round button of a row), draw a rectangle, an ellipse and a line; switch the grid
and Snap off and on, change the step of the grid; zoom with the wheel and pan with the middle button.
**Expect** A shape goes on the active layer and is selected, and the tool goes back to Select. With Snap the corners of
a shape land on the grid. The grid and the rulers follow the zoom; the numbers of the rulers are round millimetres.

Note: as expected: the shapes went on the active layer with their corners on the grid, the tool went back to
Select, the wheel zoomed, the middle button panned, the rulers followed. The ellipse showed a height of 10.001
mm (its curves are within 0.001 mm of a true ellipse); the panel now shows 0.01 mm.

## 7. Aligning and spreading out

**Do** Select three objects, try every align button and both Spread out buttons.
**Expect** Each aligns the edges or centres of the selection, and Spread out leaves equal gaps with the first and the last
where they were. Each is one step of Undo.

Note: as expected. Finding 8: a Spread out that moved nothing (the gaps were equal already) was still a step of
Undo, so the next Undo seemed to do nothing; fixed in the core (test in `session.rs`).

## 8. Layers

**Do** Add a layer, rename it, change its colour, move it up and down, move the selection to it with ⇥, switch it on and
set power, speed and passes, then remove it with ✕ and undo that.
**Expect** Every change shows at once and is one step of Undo; the order of the rows is the order of cutting; removing a layer
removes what is on it, and Undo brings both back where they were. A value that is not valid (power 150) is marked red and Prepare
is not possible.

Note: as expected, without the colour (a native dialog, not tried). Removing a layer took its three shapes, and
Undo brought both back.

## 9. Undo and redo

**Do** Undo until nothing is left, then Redo to the end (buttons and Ctrl+Z, Ctrl+Shift+Z, Ctrl+Y).
**Expect** Every step comes back exactly as it was, in the right order, and Redo brings all of it back. A new change after an Undo
makes Redo impossible.

Note: as expected: about 30 steps undone to an empty project and redone; the canvas at the same place of the
history was the same to 16 px of 666,000 (smoothing of edges).

## 10. Saving and opening

**Do** Save as a new file; change something; try to close the window; choose Cancel; press New and choose Cancel; save; open the file
again in a new start of the application; open it in a text editor.
**Expect** The title shows the name of the file and a `*` only when there are changes that are not saved. Closing the window and New ask
before they throw changes away, and Cancel keeps them. The opened project is exactly the one that was saved, with its layers and their
settings. The file is readable JSON that starts with `"format": "vojeto-project"` and `"version": 1`.

Note: as expected: the dialogs in Slovak, the `*` only with changes, Cancel kept the window and the project,
and the project opened in a new start of the application was the one that was saved (the step of the grid is a
setting of the window, not of the project). Finding 9: the page as a whole scrolled with the side panel; fixed.

## 11. A job from the project (fake machine)

**Do** With `fake = true`: connect `fake:laser`, switch a layer on, Prepare, Start and confirm.
**Expect** The job runs to "Finished". After any change of the document, even an Undo, the job is no longer prepared and Prepare is needed
again.

Note: as expected: 78 lines, Finished, the head at the end of the line; an Undo made the job not prepared.
Finding 10: the list of ports had 32 `/dev/ttyS*` in no order before the fake ports; fixed, USB and ACM ports
first and numbers in their order (`machine::serial::in_order`). No real port was opened.

## 12. Slovak

**Do** Switch the language to SK and repeat a few steps, including the dialog of Save as and the question about changes that are not saved.
**Expect** Every text of the window and of the dialogs is in Slovak.

Note: as expected, in Slovak and in English, the native dialogs too.

## 13. Finish

- Findings to fix now, and the ones to take into milestone 4: findings 1 to 6 and 8 to 10 are fixed, with tests
  where they can be tested. For later: a resize that snaps (finding 7), and a look at the editor on the laser
  computer (NVIDIA) and under Wayland.
- Signed (date, name): 2026-11-26, Claude, at the request of the maintainer.
