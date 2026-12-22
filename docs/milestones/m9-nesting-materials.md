# Milestone 9: Nesting and the library of materials

## Goal

The maintainer chooses the values of a layer by the name of a material instead of remembering them, and
lets the program lay parts out on a sheet or a roll so that little of it is wasted.

## Done when

- CI proves it: a material is saved, survives a restart of the server and is used from another computer; every
  layout that the nesting gives lies inside the material, with the gap kept between all the parts, and
- the maintainer has gone through `docs/acceptance/m9-nesting-materials.md` on the laser, the plotter
  and the mill, and
- Rezik 0.5.0 is released.

## Decisions made for this milestone

### The library of materials

- **A material belongs to a machine and is kept by its server**, in `rezik.toml` under the machine. The same
  power burns differently on another laser, and the library is then the same from every computer.
- **An entry is a name, the values and a note.** The name is one text that the user makes up, such as
  "Plywood 3 mm, cut". The note holds what the program cannot set, such as the force of the knife, which is
  set on the panel of the plotter.
- **The values depend on the machine:** the laser has the whole setting of a layer (power, speed, passes, and
  the lines or the shading of an engraving); the plotter its tool, passes and fill; the mill the tool
  and its feed, plunge, speed of the spindle and depth of a pass.
- **For the mill a layer may have cutting values of its own**, which come before those of the tool. Today they
  belong to the tool only, so one tool cannot cut plywood and aluminium differently. The format of a project
  becomes version 5; older ones still open. The depth of a cut stays with the layer: it comes from the drawing.
- **Using a material copies its values into the layer.** There is no link: a project cuts tomorrow as it
  did today, also when the library has changed or the project is opened elsewhere.
- **It is made from a layer that works:** "Save as a material" on the layer. An entry of the same name is
  replaced after a question. Entries are renamed and removed in the settings of the machine.
- **Saving a material does not drop a prepared job**, as a change of the settings does. It is a message of its own;
  the protocol becomes version 7.
- **The library starts empty.** Values from somebody else's machine would be a guess that burns.

### Nesting

- **The solver is `sparrow`** on `jagua-rs` (tried in experiment E2). It lays parts into a strip of a fixed width
  that is as short as possible. Our code around it is written from its documentation; nothing is taken from
  Plotcut, which is GPL.
- **The material is a roll (its width) or a sheet (its width and length), one at a time.** When the parts do not fit on
  the sheet, nothing is moved and the application says how long the sheet would have to be. Dividing parts among several
  sheets is not done.
- **A part is an outer closed shape with everything that lies in it**: its holes, its engraving, also on other layers. They
  move together. A curve that lies in no closed shape is a part of its own. "Keep the selection together" makes one
  part of everything selected, for a text without an outline.
- **The user gives** the size of the material, the edge to keep free, the gap between the parts, the number of
  pieces, and how the parts may turn: not at all, by 180°, by 90° (the grain of plywood), or freely.
- **For the mill the gap is at least the diameter of the widest tool that cuts around parts**, otherwise the tool would cut into the
  neighbour. A smaller one is refused with the reason.
- **No part is laid into the hole of another one.** The solver knows only outlines without holes.
- **It works in the background for a time that the user chooses** (10 s at first), with Cancel, and the window stays usable.
  When the drawing has changed meanwhile, the result is thrown away and the application says so.
- **The result is an ordinary change of the drawing:** one step of undo, moved and copied objects that can be edited. The
  layout begins at the origin, at the bottom left.
- **Every layout is checked by our own code** before it is used: all the parts there, inside the material, the gap kept. A
  layout that fails is refused; it costs less than a spoiled sheet.

### Both

- **Dependencies, each only after the maintainer's word** (experiment E5 says what exactly they bring): `sparrow` (MIT, from its git
  repository at a fixed commit, it is not on crates.io) and `jagua-rs` (MPL-2.0, used unchanged).
- **Nothing is sent to a real machine by the assistant.** The fake devices and the simulator are used.
- **The version is 0.5.0.** The tag and the publishing wait for the maintainer's word.

## Work packages

Tick a package when its check passes. The library comes first: it is smaller and helps with every job.

### P1: The library in the server

- [x] The entries of a machine in `rezik.toml`, the message that changes them, protocol 7. A file of 0.4.0 opens as it is.
- Verified by: tests of the server (saved, read after a restart, a prepared job stays, a second client sees the change);
  the snapshot `ui/src/lib/protocol.ts`.

### P2: Cutting values of a layer for the mill

- [x] Optional feed, plunge, spindle speed and depth of a pass in a layer, format 5.
- Verified by: tests of `cam` and `doc`; projects of the versions 1 to 4 open; the snapshots of toolpaths and G-code do not change.

### P3: The library in the application

- [x] Choose a material on a layer, save one from a layer, rename and remove in the settings; both languages.
- Verified by: tests of the UI; the smoke test saves a material, uses it on another layer and prepares the job.

### E5: Experiment, nesting of real drawings

- [x] `sparrow` with 10, 50 and 200 parts, with the gap, on the time and the threads of a common computer; what it does with small,
      thin and almost identical shapes; whether it can be cancelled; the licences of all it brings.
- Verified by: `docs/experiments/e5-nesting.md`, and the maintainer's consent to the dependencies.

### P4: Nesting in the core

- [x] Parts found in a document, copies, the solver, the check of a layout, one command of the document.
- Verified by: tests with holes, engravings inside and open curves; over many random sets of parts no layout overlaps, leaves the
  material or breaks the gap; a set that cannot fit is refused.

### P5: Nesting in the application

- [ ] The dialog, the work in the background with progress and Cancel, the material drawn on the canvas, both languages.
- Verified by: tests of the UI; the smoke test lays out several pieces of a part with a hole, undoes it, and prepares the job.

### P6: Documentation and the release prepared

- [ ] The guide, README, CHANGELOG, architecture, the version 0.5.0, the maintainer's checklist.
- Verified by: the tests of the links and of the versions.

### P7: The maintainer's check and the release

- [ ] `docs/acceptance/m9-nesting-materials.md`: a material saved and used on each machine, from the workstation too; stickers laid out on
      the roll and cut; parts with holes laid out on plywood and cut by the laser; two parts beside each other by the mill.
- [ ] The tag and the release.
- Verified by: the list, filled in.

## Out of scope

- Several sheets at once, a rest of a sheet of an irregular shape, parts in the holes of other parts
- One cut shared by two parts
- A test pattern that finds the power and the speed for a material
- A library shared among machines or people, import and export
- The tasks put off from milestones 7 and 8 (the maintainer's choice, 2026-12-22)
- Printed circuit boards
