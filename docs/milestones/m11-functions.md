# Milestone 11: Functions for the work at the machines

Status: approved by the maintainer on 2026-12-25, with the three dependencies.

## Goal

What is missing in everyday work: nothing is lost by a crash, a new material is tried in one job, the mill goes gently into
the material, and a text, a DXF or a printed sheet can be cut without another program.

## Done when

- P1 to P12 and P14 are ticked, each with its check, and CI is green for the last commit, and
- the maintainer has gone through `docs/acceptance/m11-functions.md` on the three machines (P13), and
- Rezik 0.7.0 is released.

## How it is made without the maintainer

- The packages are done in the order below, each in commits of its own on `master`. A package is ticked when its check passes, `scripts/check.sh sim`
  is ok, the real window was looked at on a virtual screen (light and dark, Slovak and English), and CI is green. A red CI is repaired before
  the next package.
- **No question stops the work.** What is not decided here is decided the simple way and written under "Decided on the way"
  at the end of this file.
- **A package that does not work out is left out**, not bent: after an honest try it is taken out of the code, its box stays empty with
  the reason, and the next one starts. This is expected most of P10 and P11.
- **Nothing is sent to a real machine**: only the fake devices and grbl-sim. No tag, no release, no installation on the machines.
- **Every new function is off, or 0, until it is switched on**, so the toolpaths, G-code and HPGL of today do not change. A regression
  snapshot that would change is a mistake of the package. New snapshots are added for what is new, and an expected project may get new fields.
- **What a function would do to a real machine is checked by tests that do not use its own code**: the way of the tool is replayed over a grid of heights
  (mill) or over a picture (laser and plotter), and what was taken away is compared with what was drawn.
- At the end the whole difference since 0.6.0 is reviewed once more, and what is found is repaired.

## Decisions made for this milestone

- **Formats:** protocol 8 and project format 6 are not released, so new fields go into them with defaults and need no new
  number. The toolpath format gets a new number only if it needs a new operation (P3). The server and the application are updated together anyway.
- **Dependencies, approved with this plan:**
  - `dxf` (MIT) to read DXF files (P8),
  - `ttf-parser` (MIT OR Apache-2.0) for the outlines of letters, and `fontdb` (MIT) to find the fonts of the system (P7).

  Their own dependencies are checked by the list of licences when they are added. If one is not permissive, or does not
  build for Windows and arm, it is not used: DXF then gets a small reader of its own, and a text a font chosen as a file.
  Nothing else is added.
- **Out of the plan stay** the printed circuit boards, the probe of the mill and a Raspberry Pi.

## Work packages

### P1: Nothing is lost

- [x] The open project is kept in the data directory of the application a few seconds after a change. After a crash or a power cut the next start offers it;
      a normal end takes it away. The menu File has the last eight projects. A copy that cannot be written or read is said in the window and never stops the start.
- Verified by: tests of the session (a kill between two changes, a damaged copy, a full or read-only directory); the application is killed
  on the virtual screen and started again.

### P2: A grid of copies

- [x] The selection in rows and columns with a gap, as one step of undo. Tabs placed by hand go with the copies.
- Verified by: tests of places and undo; a look at the window.

### P3: The laser: lead-in and air

- [x] **Lead-in:** a cut of a closed shape begins beside it, on the side of the waste, a given length from it. Where there is no room it begins on the
      line as today. It respects the kerf and the tabs.
- [x] **Air:** a layer can switch the air on (`M8`) and off (`M9`). It is always off at the end, after Stop and after a fault.
- Verified by: tests that the lead-in never touches a part, also with a kerf and in narrow holes; new G-code snapshots; grbl-sim takes the
  commands; the fake device has the air off after Stop.

### P4: The laser: a test of a material

- [x] A job of squares with the power along one side and the speed along the other, with their numbers engraved, for a cut, a fill or an engraving. A click on
      the best one puts its values into the material. The open drawing is not touched.
- [x] A square to measure the kerf: the user types its measured side, and the kerf goes to the material.
- Verified by: tests that each square has the power and the speed that its place says, and that the whole fits the given size; the smoke test goes from the pattern to
  the saved value.

### P5: The mill: a gentle way in

- [x] **Ramp:** the tool goes down along its way at a given angle, or in a circle in a pocket, and straight down only where there is no room, which the window
      says. Off for the layers that exist and for new ones, until it has been tried on the mill.
- [x] **Finishing pass:** a given amount is left at the walls and taken by a last pass at full depth.
- Verified by: the grid of heights: nothing below the asked depth, nothing taken from the part, no slope steeper than the angle, tabs left whole;
  new snapshots; a run on grbl-sim.

### P6: The pocket that came out too deep

The cause is not known: the toolpath was exact, Z measured right, and another program cuts too deep too. It cannot be repaired without the mill, so it is
prepared for a short measurement.

- [x] A test piece in `docs/acceptance/samples/`: pockets 0.5, 1, 1.5 and 3 mm deep in one and in more passes, and a table that says what the measures mean: the same
      error everywhere is the zero or the tool pulled out of the collet, a growing one is the scale of Z, one that grows with the passes is
      lost steps.
- [x] No correction is added blindly.
- Verified by: the grid of heights shows the asked depths for the test piece, through the G-code and grbl-sim.

### P7: Text

- [x] A tool for a text: the font, the height in mm, the spacing, the alignment, more lines, Slovak letters. It can be edited later. The project keeps its curves too, so it cuts
      the same on a computer without the font. Letters that overlap are joined.
- Verified by: tests with a free font in the test data (the size, the accents, holes of letters, a missing letter and a missing font); a project opened without the font; a
  look at the window.

### P8: DXF

- [x] Import of lines, polylines with arcs, circles, arcs, ellipses, splines and blocks, with layers and units. Ends that meet are joined into closed
      shapes. What was left out is listed; a file with no unit asks for one, with mm chosen.
- Verified by: drawings made for the tests, one for each kind and unit, and damaged files; none may crash the application.

### P9: Going on with a job that was broken off

- [x] After Stop, a fault or a lost connection the application offers to go on, from the place where the job ended or from another one chosen on the drawing. The start is moved
      back by a little. The user confirms that the origin still holds; for the mill the tool first goes up to the safe height and the spindle turns before it goes down.
      The place survives an end of the application.
- [x] The plotter does not say where it is, so there the place is always chosen by hand.
- Verified by: jobs broken off at many places on the fake devices, where the two parts together must give the picture of the whole job; grbl-sim; the first move after a start is
  never in the material.

### P10: The mill: V-carving

- [x] An operation where a V bit goes as deep as the shape is wide, up to a greatest depth. First an experiment (`docs/experiments/e6-vcarve.md`)
      with our own code, no new dependency and nothing taken from GPL programs.
- Verified by: the grid of heights: letters are within 0.1 mm of the drawn outline at the top, and corners are sharp; a page of text is made within 5 s. If the experiment
  does not reach it, the package is left out.

### P11: The plotter: cutting around a print

- [x] Marks around the drawing and a file for the printer (SVG). The user sets the origin over the first mark on the panel. The application then sends the raised head to the other
      marks, the user moves it by small steps until it fits, and the job is turned, scaled and skewed to the sheet.
- Verified by: the fake plotter with a sheet that lies crooked and is stretched: the cut is within 0.1 mm of the print. If the plotter really moves as finely as this
  needs is seen only in P13.

### P12: The whole and the release prepared

- [x] A review of all changes since 0.6.0 and repairs. The speed of the editor still at least 30 fps. The guide, the architecture, CHANGELOG, a new picture of the window, the
      version 0.7.0, a try of the packages in CI without a release.
- [x] `docs/acceptance/m11-functions.md`: a short list for each machine, the most important first, with the projects prepared. It also has what waits since 0.6.0: the estimate of time,
      dogbones, the offset fill, tabs, the direction, the kerf, changing the speed and the power of a running job.
- Verified by: `scripts/check.sh sim`, CI, the tests of links and versions, the try of the packages.

### P14: Only the selected objects, and the start of a job

Added on 2026-12-25 on the maintainer's wish, before the release.

- [x] **Only the selected objects** are cut, of the layers that are on. The choice stays on after a job and goes off with another project.
- [x] The origin of the machine is **the origin of the drawing** or **the corner of what is cut**, the same on all three machines. The core moves a copy of the document
      before the toolpath is made (`moved`). Around a print the marks say the place.
- [x] The chosen objects are cut as in the job of the whole drawing (`plan_only` of `cam`): the others still say what is a hole, which islands
      stay and what a lead-in keeps away from. On a plotter a part lies where the whole job has it, also with the knife offset.
- [x] The server keeps where a moved job lies on the drawing (`Laid`, `Snapshot::laid`), so every client shows the head and the place to go on from.
- [x] The ring of the head and the place to go on from hold while the selection changes, also after the application was started again.
- Verified by: tests of the core for the three machines and of the logic of the UI, the fake machines in the real window.

### P13: The maintainer's check and the release

- [ ] The list on the laser, the mill and the plotter; repairs of what did not pass.
- [ ] The tag and the release, on the maintainer's word.

## Decided on the way

- P12: shapes of one layer that overlap are refused for a pocket and for carving, with the advice to join them or to put them on layers of their own. What is inside is not clear there, and before that the
  program hung or cut outside the drawing. Rezik does not join shapes by itself, only the letters of a text.
- P12: a floor that needs more than 500 rings of a V bit (some 115 mm wide with 60 degrees) is refused with the advice to make a pocket of it on another layer.
- P12: during a change of the tool neither the settings nor another job are taken: the job that waits would be lost.
- P11: there are four marks, although three would do: the fourth shows a mark that was missed. The first one is also found with the arrows, so the origin may be set before it. That is needed when the sheet
  is turned so that another mark lies before the first one, as the head cannot go before the origin.
- P11: whether the plotter takes a move to a place while no job runs, and how finely it moves, is only seen in P13.
- P10: the experiment reached the goal (`docs/experiments/e6-vcarve.md`), so carving is in. The middle of a stroke is gone through twice, once for each wall.
- P10: the floor of a shape that is wider than the bit reaches is cut with the V bit too, in lines for ridges of 0.1 mm. There is no second tool for it in one layer; a pocket in another layer does it.
- P9: the job goes on from the G-code or HPGL that was sent, and not from the drawing. It is the same for all three machines, and it holds also when the drawing was changed.
- P9: only the last job is kept, one for the whole computer. Starting another job ends the offer.
- P9: the start is moved back by 1 mm on the laser and by 5 mm on the mill, but not over a move with the tool up. A plotter starts exactly at the chosen place.
- P8: a small reader of our own (`geom::dxf`) and not the crate `dxf`. Its licences would do, but it silently throws away the entities that it does not
  know, and what was left out has to be listed. It would also bring over 20 crates for the few entities that can be cut. A binary DXF is refused
  with the advice to save it as a text, a spline given only by the points it goes through is left out and listed.
- P8: ends are joined only where exactly two meet (within 0.01 mm). Where three lines meet, it is not known which belong together.
- P7: the height of a text is that of a capital letter, which can be measured with a ruler, and not the size of the font in points.
- P7: the letters are placed by their widths and by the `kern` table of the font. Newer fonts keep that in `GPOS`, which is not read:
  the letters then stand as wide as they are, and the spacing can be set.
