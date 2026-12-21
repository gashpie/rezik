# Milestone 6: Plotter

## Goal

The maintainer cuts a sticker from foil with the drag knife and draws a drawing with a pen on the
plotter, from the same project that can go to the laser, and changes between the machines in the
application.

## Done when

- CI proves it: the HPGL postprocessor with snapshots, the compensation of the knife, the driver on a
  fake plotter, several machines in the settings, and the smoke test with the fake plotter, and
- the maintainer has gone through `docs/acceptance/m6-plotter.md` on the real plotter, with a short
  check that the laser works as before, and
- Rezik 0.2.0 is released.

## Decisions made for this milestone

- **A machine has a kind**: `grbl-laser` or `hpgl-plotter`. The configuration keeps a **list of
  machines**, each with a name, a kind, a port, the speed of the line and a profile. One machine is
  connected at a time. An old `rezik.toml` with a single `[machine]` is read as one laser. The protocol
  becomes **version 4**: the list of machines, the choice of one, and the kind and the abilities of the
  machine in the state.
- **The driver of the plotter is a second implementation beside GRBL**, with the same commands and
  events. The plotter never answers, so it has no state and no position, **the origin is set and the
  head is moved on the panel of the plotter**, the progress is the count of bytes sent, and a lost
  machine is known only from a failed write. Stop and pause stop sending; what is already in the memory
  of the plotter is still cut. The UI shows only what the machine can do (by the abilities that the
  server reports), and says so at Stop.
- **The pace of sending is time.** After every command the driver waits the length of the move divided
  by the speed of the machine. The speed is a setting of the machine (100 mm/s by default) and has to
  be the one set on the panel; the guide says so. No flow control is used, because the machine has none.
- **A layer has settings for the plotter beside those for the laser**: the tool (knife or pen), the
  count of passes, and for the pen an optional hatching. So one project goes to both machines. The
  project format becomes **version 3**; older ones are read.
- **The compensation of the knife is computed in `cam`**, in millimetres, before the profile of the
  machine: the offset of the tip, the overcut at the end of a closed path, and turning the knife before
  the first cut. The offset and the overcut are **settings of the machine** (they belong to the blade,
  not to the drawing). The order of cutting stays that of `cam::order` (holes before outlines).
- **HPGL** is made in `post` from the same toolpath as G-code (`Rapid` is pen up, `Feed` is pen down),
  with the same profile of axes and scale. The plotter refuses a raster and a move off the plane. Speed
  and force are not sent; they are set on the panel.
- **The calibration** uses the guide of milestone 5 with the same pattern, cut or drawn.
- **Nothing is sent to the real plotter by the assistant.** The fake plotter is used; the check on the
  machine is the maintainer's.
- **Plotcut is not a source.** The maintainer's earlier program for the plotter is GPL-3.0-only (a port
  of Inkcut). Only facts about the machine are taken from it: the values of its configuration and the
  bytes in its log (`docs/machines/plotter.md`). Its code is not read as a model and nothing is copied.
- **The version is 0.2.0**, released by the same workflow. The tag and the publishing wait for the
  maintainer's word.

## Work packages

Tick a package when its check passes.

### P1: The record of the machine

- [x] `docs/machines/plotter.md`: the model, the line, the axes, the scale, the shape of the commands
      and the pace, from the configuration and the log of Plotcut.
- [x] A sample of the commands that were really sent, as test data.
- Verified by: the maintainer reads the record; a test that the sample is HPGL that the fake plotter
  of P3 takes (written with P3).

### P2: Several machines and the kind of a machine

- [x] The list of machines in the configuration and in the protocol, the old file read as one laser.
- [x] The choice of the machine in the application.
- [x] One interface for the drivers.
- Verified by: tests of the server (several machines, saved, an old file, a change refused during a
  job); the snapshots of G-code do not change; the smoke test.

### P3: HPGL and the driver of the plotter

- [x] `post::hpgl` and the outline of a job with the pen up.
- [x] A fake plotter (its memory, its pace, bytes lost when the memory overflows).
- [x] The driver with the pace of time.
- Verified by: snapshots of HPGL from the samples of `cam` (`crates/post/tests/expected-hpgl/`); tests
  of the driver on the fake plotter (a whole job without an overflow, stop, a pulled cable).

### P4: The operations of the plotter

- [x] The pen: outlines, and hatching with `geom::hatch`.
- [x] The knife: the offset, the overcut, the turn before the first cut.
- [x] The project format 3 and the panel of layers by the kind of the machine.
- Verified by: tests of the compensation (the tip of the knife follows the drawn path within a
  tolerance, sharp corners, a closed path with an overcut); snapshots of the toolpath; an old project
  opens.

### P5: The plotter in the application

- [x] The panels of the machine and of the job by the abilities (no jogging, no unlock, no origin),
      warnings of the plotter in place of those of the laser.
- [x] The calibration guide for the plotter.
- [x] The messages in both languages.
- Verified by: tests of the UI; the smoke test with `fake:plotter` from the choice of the machine to a
  finished job.

### P6: Weeding frames

- [x] A rectangle around the job with a margin, and optional lines that divide it, as an option of a
      job for the knife.
- Verified by: tests of the geometry and a snapshot.

### P7: Long jobs from a roll

- [x] A job divided into panels along the feed.
- [x] A test of the accuracy of the feed on a long path, there and back.
- Verified by: tests of the division (no path is lost, the order of the panels); the test on the
  machine is in the maintainer's list.

### P8: The documentation and the release

- [x] The guide and the README about the plotter, `CHANGELOG.md`, the architecture (the kind of a
      machine, the protocol 4, the stale sentence about relative moves), the version 0.2.0.
- Verified by: the tests of the links and of the versions.

### P9: The maintainer's check and the release

- [x] `docs/acceptance/m6-plotter.md`: the calibration, a cut of foil with the knife, a drawing with the
      pen, a frame, a long job, stop, a pulled cable; and a short check of the laser.
- [x] The tag and the release: Rezik 0.2.0, 2026-12-21.
- Verified by: the list, filled in.

## Suggested order

This order is a suggestion, not part of the agreed plan.

P1, P2, P3, P4, P5, P6, P7, P8, P9. Only P9 waits for the maintainer.

## Out of scope

- The other functions of Plotcut: copies, a shortest line, a test pattern of the force, an extension
  for Inkscape
- Registration marks and cutting what was printed
- Plotters connected as printers, languages other than HPGL (GPGL, DMPL)
- Finding the kind of a machine on its own, two machines connected at once
- The mill (milestone 7)

## Notes for later milestones

- No new dependency is expected. If a package needs one, the maintainer is asked, with its licence.
- P2 and P3: the snapshot `ui/src/lib/protocol.ts` changed on purpose (the protocol 4: the kind, the list
  of machines, the abilities, the speed of a plotter). The snapshots of G-code did not change. The
  snapshots of HPGL (`crates/post/tests/expected-hpgl/`) are new; the square of 10 mm comes out as
  `PU200,200; PD600,200; ...`, the same numbers as its G-code times 40.
- P3: a job on the plotter ends with the tool up where the last cut ended, and the head stays there.
  Plotcut sent nothing after the last cut, which left the knife down; that was not copied.
- P3: the fake plotter is as fast as the setting `speed` of the machine unless a test gives it a speed
  of its own (`fake:plotter?speed=200`), and has a memory of 256 bytes. The real size is not known.
- P3: when the profile inverts an axis, a laser cuts on the other side of its origin. A plotter cannot,
  so its job is moved until nothing lies below the origin, and the drawing is mirrored within the job.
  The place of the drawing relative to the origin is lost on that axis.
- P8: a manual run of `release.yml` (2026-11-29, commit `5ffd2d7`, run 46248715398) built every package of
  0.2.0 and tried it on Ubuntu, Fedora and Windows, as for 0.1.0. No release was made.
- P8: the stale sentence of the architecture about relative moves of the laser was put right. The example
  configuration of milestone 2 (`docs/acceptance/rezik.example.toml`) is still of the old form with one
  `[machine]`, which is read as one laser.
- P7: panels put the cuts in another order and divide no path: a path belongs to the panel in which it
  begins along the feed, a hole goes with the shape around it, and a path that is longer than a panel
  is done whole. The length of a panel is a setting of the machine (`panel`, 0 is off). The fill of a
  pen is not done in panels.
- P7: **which axis feeds the material is not known for the SK-870T.** It is taken to be the x of the
  machine, as on most cutters, which with the swapped axes of the maintainer is the y of the drawing. The
  setting `feed_axis_y` says the other. The feed test shows it at once: it must feed the material by the
  length, and not run the head across. The test runs the length there and back three times with the tool
  up and draws a mark at the start after each; what it shows on the real machine is seen in P9.
- P7: `ui/src/lib/protocol.ts` changed for the two settings.
- P6: the weeding frame is an option of the job in the panel of the job (on or off, the margin, the
  dividing lines). It is not kept in the project or in the configuration: after a restart it is off. A
  dividing line is put only in a gap between the shapes along x or along y, where a straight line from
  side to side of the frame crosses no shape; shapes that overlap along an axis get no line there. The
  frame is cut after all the layers, with the blade, and only when the knife cut something. New snapshot:
  `crates/cam/tests/plot/open-and-closed-frame.txt`.
- P5: the calibration guide of a plotter asks for no power and no origin of the application. Its pattern
  is drawn with no compensation of the knife, so that it measures what the axes do and nothing else. A
  plotter starts every job in its corner, so of the pictures only the way the letter F lies counts.
- P4: snapshots changed on purpose: the `project.rezik` of the five samples of `cam` are of the format 3
  now (the version, and `plot` in every layer, off, with a knife and one pass), and `ui/src/lib/protocol.ts`
  has the offset of the knife and the overcut. New: `crates/cam/tests/plot/open-and-closed-knife.txt`.
  A project of the format 2 is kept as `crates/doc/tests/projects/version-2.rezik` and still opens.
- P4: the compensation of the knife is checked against a model of the knife, a tip that is dragged behind
  the holder at the distance of the offset: the tip stays within 0.02 mm of the drawn path and reaches
  every corner, also the sharp ones of a star, and the same model without the compensation misses the
  corners. The real blade is first seen in P9. The offset and the overcut are 0 until the user sets
  them, which cuts as Plotcut did for the maintainer (with no filter).
- P4: the direction of the blade at the very first cut of a job is not known. It is taken to point along
  the first piece; if it does not, the first few tenths of a millimetre are off, and an overcut closes
  a closed shape all the same.
- P4: a pen that fills draws the outlines first and the lines of the fill after them. The fill of a pen
  starts at a gap of 1 mm and 45 degrees. A layer is switched on for the plotter on its own, so a layer
  that engraves on the laser is simply off for the plotter. A move of the plotter has no speed in the
  toolpath (0): the speed is set on the panel.
- P3: a plotter whose cable (not the USB adapter) is pulled out is not noticed: nothing answers
  anyway. The job is sent to its end.
- After P8, asked by the maintainer before the check: the long side of the test pattern of the
  calibration is typed (50 to 2000 mm, 100 to start with), for the laser too. On 100 mm a ruler that
  reads to 0.5 mm gives the scale to half a percent, which is too rough.
- After the check of 2026-12-21 (parts 2 to 13), by the maintainer's choice, before the release: the
  driver counts the time to lift or lower the tool (`tool_time`, 80 ms, from a measured 85 ms a
  change of the pen), because Pause and Stop came 4 to 5 s late on a fill. Two opposite corners of a
  square cut with the knife had stayed round at every offset; that was taken for play of an axis,
  and a take-up of the play with a test of it was added. The test showed no play, and the corners came
  out sharp with the new pace alone, so the take-up was removed again (the maintainer's choice). The
  protocol 4 got the setting `tool_time`, and `ui/src/lib/protocol.ts` changed with it. No snapshot of
  a toolpath, of G-code or of HPGL changed.
