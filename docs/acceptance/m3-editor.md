# Milestone 3 acceptance: the editor and the project format

Done by the maintainer in the application, without a machine. Each step says what to do and what
to expect; write anything that is not as expected, or that is awkward to use, in its `Note`. The
milestone is done when every step is as expected or its note is turned into a task.

| | |
| --- | --- |
| Date | ___ |
| Commit | ___ |
| Computer (and graphics card, if it is not this workstation) | ___ |

## 1. Start

**Do** Build and start the application: `cd ui && npm ci && npm run build && cd .. && cargo run --manifest-path ui/src-tauri/Cargo.toml`.
To try a job at the end without a machine, put `fake = true` in the configuration (`vojeto.toml`, see
`docs/acceptance/vojeto.example.toml`).
**Expect** The window of Vojeto with the title "New project", the toolbar, an empty canvas with rulers and a
grid, and the panels Selection, Layers, Machine and Job.

Note: ___

## 2. Importing drawings

**Do** Import `docs/acceptance/samples/orientation.svg`, then `docs/acceptance/samples/rectangle-100x50.svg`.
**Expect** Both drawings in the canvas, the layers `orientation` and `rectangle`, each in its own colour and
switched off (grey). Each import is selected when it comes in. The title has a `*`. Undo takes away the second
import as one step, Redo brings it back.

Note: ___

## 3. Selecting

**Do** Click an object; Shift+click another one; click on nothing; drag a frame around both from an empty
place; Ctrl+A; Escape.
**Expect** A click selects the object on top (also a click inside a closed shape), Shift adds and takes away,
a click on nothing clears the selection, the frame selects only what lies wholly inside it, Ctrl+A selects all,
Escape selects nothing. The panel Selection shows X, Y, W, H and the number selected.

Note: ___

## 4. Moving

**Do** Drag a selected object near the edge or the centre of another one; move it with the arrow keys and with
Shift and an arrow; type a value in X and in Y.
**Expect** While dragging, the object snaps to edges and centres (a magenta guide shows it) and to the grid when
Snap is on; one drag is one step of Undo. An arrow moves by 1 mm, with Shift by 10 mm. A value of X or Y puts the
top-left corner of the selection there, in mm from the origin (the cross).

Note: ___

## 5. Size, mirror and turn

**Do** Drag a corner handle, an edge handle, and a corner with Shift; type W with "Keep the ratio" on and off;
press the two Mirror buttons; drag the round handle above the frame, also with Shift; type an angle.
**Expect** The opposite corner or edge stays where it is; Shift and "Keep the ratio" keep the proportion; going past
the opposite side mirrors; the round handle turns about the centre, with Shift in steps of 15 degrees; the angle field
turns to that angle. A curve stays smooth at any size (the cut is divided after the size is set).

Note: ___

## 6. Shapes, grid and rulers

**Do** Choose the active layer (the round button of a row), draw a rectangle, an ellipse and a line; switch the grid
and Snap off and on, change the step of the grid; zoom with the wheel and pan with the middle button.
**Expect** A shape goes on the active layer and is selected, and the tool goes back to Select. With Snap the corners of
a shape land on the grid. The grid and the rulers follow the zoom; the numbers of the rulers are round millimetres.

Note: ___

## 7. Aligning and spreading out

**Do** Select three objects, try every align button and both Spread out buttons.
**Expect** Each aligns the edges or centres of the selection, and Spread out leaves equal gaps with the first and the last
where they were. Each is one step of Undo.

Note: ___

## 8. Layers

**Do** Add a layer, rename it, change its colour, move it up and down, move the selection to it with ⇥, switch it on and
set power, speed and passes, then remove it with ✕ and undo that.
**Expect** Every change shows at once and is one step of Undo; the order of the rows is the order of cutting; removing a layer
removes what is on it, and Undo brings both back where they were. A value that is not valid (power 150) is marked red and Prepare
is not possible.

Note: ___

## 9. Undo and redo

**Do** Undo until nothing is left, then Redo to the end (buttons and Ctrl+Z, Ctrl+Shift+Z, Ctrl+Y).
**Expect** Every step comes back exactly as it was, in the right order, and Redo brings all of it back. A new change after an Undo
makes Redo impossible.

Note: ___

## 10. Saving and opening

**Do** Save as a new file; change something; try to close the window; choose Cancel; press New and choose Cancel; save; open the file
again in a new start of the application; open it in a text editor.
**Expect** The title shows the name of the file and a `*` only when there are changes that are not saved. Closing the window and New ask
before they throw changes away, and Cancel keeps them. The opened project is exactly the one that was saved, with its layers and their
settings. The file is readable JSON that starts with `"format": "vojeto-project"` and `"version": 1`.

Note: ___

## 11. A job from the project (fake machine)

**Do** With `fake = true`: connect `fake:laser`, switch a layer on, Prepare, Start and confirm.
**Expect** The job runs to "Finished". After any change of the document, even an Undo, the job is no longer prepared and Prepare is needed
again.

Note: ___

## 12. Slovak

**Do** Switch the language to SK and repeat a few steps, including the dialog of Save as and the question about changes that are not saved.
**Expect** Every text of the window and of the dialogs is in Slovak.

Note: ___

## 13. Finish

- Findings to fix now, and the ones to take into milestone 4: ___
- Signed (date, name): ___
