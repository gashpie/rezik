# Milestone 7: Mill

## Goal

The maintainer cuts a part out of plywood on the mill (an outline with tabs, a pocket and holes) and
engraves a text, from the same project that can go to the laser and the plotter, with a change of the
tool in the middle of the job.

## Done when

- CI proves it: the offset of a path and the pocket, the G-code of the mill with snapshots, the zero of
  Z and the probe on the fake GRBL device, the change of the tool on the fake device and on grbl-sim,
  and the smoke test with `fake:mill`, and
- the maintainer has gone through `docs/acceptance/m7-mill.md` on the real mill, with a short check that
  the laser and the plotter work as before, and
- Rezik 0.3.0 is released.

## Decisions made for this milestone

- **A new kind of machine, `grbl-mill`**, with the same GRBL driver as the laser. Its settings: the
  highest speed of the spindle (`$30`), the safe height, the speed of jogging in Z and the thickness of
  the plate of the probe. Homing is off by default: `$H` drives the axes of this mill into its stops
  (`docs/machines/mill.md`). The mill has `$22=1` and so starts in an alarm; Rezik says why and offers
  Unlock, which exists already. The protocol becomes **version 5** (0.2.0 was released with 4).
- **The Z axis in the application:** jogging Z up and down, **Set Z zero** (`G10 L20 P1 Z0`, for a zero
  found by hand with a sheet of paper, which is how the maintainer does it today) and **Probe Z**
  (`G38.2` with the thickness of the plate). The probe is optional; whether it works on this mill is
  found out in the check.
- **Tools belong to the machine:** a list in its settings, each with a number, a name, a kind (flat,
  ball or V with its angle), the diameter, the feed, the plunge feed, the speed of the spindle and the
  depth of a pass. A library of materials stays for milestone 9.
- **A layer gets a third setting, `mill`**, beside `cut` and `plot`: the operation (an outline outside,
  inside or on the line, a pocket, drilling, engraving along the line), the tool, the depth, and for an
  outline the tabs (count, width, height). The thickness of the material and the safe height are
  options of the job. The project format becomes **version 4**; older ones are read.
- **Offsetting a path by the radius of the tool, and pockets,** need a robust offset of polygons with
  holes. It is not written here: **experiment E4** chooses a library that also builds for wasm (pure
  Rust). The first candidate is `i_overlay` (MIT). The maintainer is asked before it is added, with its
  licence.
- **The G-code of the mill** is made in `post` from the same toolpath: `M3 S` with the speed of the
  spindle, passes in Z, plunges at the plunge feed, and at the end the safe height and `M5`. The
  snapshots of the G-code of the laser and of the HPGL of the plotter do not change.
- **A change of the tool:** the server divides the job at every `Op::Tool`. After a part it raises the
  tool to the safe height, stops the spindle and waits in a state of its own; the user changes the
  tool, sets the zero of Z (by paper or with the probe) and presses Continue. `M0` of GRBL is not used,
  because jogging is not possible during a feed hold.
- **The preview** of a job of the mill is seen from above, coloured by depth, with an estimate of the
  time and warnings (a depth below the material, a part of a pocket where the tool does not fit). No
  simulation of the removed material.
- **Nothing is sent to the real mill by the assistant.** The fake GRBL device and grbl-sim are used;
  the check on the machine is the maintainer's.
- **The version is 0.3.0**, released by the same workflow. The tag and the publishing wait for the
  maintainer's word.

## Work packages

Tick a package when its check passes.

### P1: The mill as a machine

- [x] The kind `grbl-mill`, its settings, protocol 5, the choice of it in the application, a warning
      against `$H`.
- Verified by: tests of the server, the snapshot `ui/src/lib/protocol.ts`, the smoke test connects
  `fake:mill`.

### P2: The Z axis

- [x] Jogging in Z, the zero of Z, the probe (`G38.2`, the answer `[PRB:...]`, an error when nothing is
      touched); the fake GRBL device with a probe.
- Verified by: tests of the driver on the fake device, a test of the server, the smoke test.

### P3: Tools

- [x] The list of tools in the settings of the machine and in the UI.
- Verified by: tests of the server and of the UI.

### E4: Experiment, the offset

- [x] A library for offsets and pockets: accuracy, arcs, holes, speed on 1,000 shapes, wasm.
- Verified by: `docs/experiments/e4-offset.md` and the maintainer's yes to the dependency.

### P4: The operations of the mill in CAM

- [x] An outline with the compensation of the tool and passes in depth, tabs, a pocket (from the
      middle out), drilling with pecks, engraving, the order (inner shapes before outer ones), the
      layer setting `mill`, the project format 4.
- Verified by: tests of the geometry (the path is the radius away from the shape within the
  tolerance; a pocket leaves no spot larger than its step), snapshots of the toolpath, an old project
  opens.

### P5: The G-code of the mill

- [x] The postprocessor; snapshots in `crates/post/tests/expected-mill/`.
- Verified by: the snapshots and a run on grbl-sim with no error.

### P6: A change of the tool

- [x] The job divided at the changes, the state of a change, Continue, Stop during a change.
- Verified by: tests of the server on the fake device, a run with two tools on grbl-sim, the smoke test.
  The smoke test of a change comes with P7, where the application can first prepare a job of the mill.

### P7: The mill in the application

- [x] The layers panel (operation, tool, depth, tabs), the options of the job (thickness, safe height),
      the preview by depth, the estimate of the time, the warnings, the calibration guide by shallow
      engraving, both languages.
- Verified by: tests of the UI, the smoke test from the choice of the mill to a finished job with a
  change of the tool.

### P8: Documentation and the release prepared

- [x] The guide (with safety: glasses, the dust of fibreglass and aluminium, clamping), README,
      CHANGELOG, architecture, the version 0.3.0, samples and the maintainer's checklist.
- Verified by: the tests of the links and of the versions.
- A manual run of `release.yml` (2026-12-21, commit `54e2967`, run 50794349084) built every package of
  0.3.0 and tried it on Linux and Windows. No release was made.

### P9: The maintainer's check and the release

- [ ] `docs/acceptance/m7-mill.md`: the zero of Z by paper and with the probe, engraving, a pocket, an
      outline with tabs, holes, a change of the tool, stop, a pulled cable; and a short check of the
      laser and the plotter.
- [ ] The tag and the release.
- Verified by: the list, filled in.

## Suggested order

This order is a suggestion, not part of the agreed plan.

P1, P2, P3, E4, P4, P5, P6, P7, P8, P9. The maintainer's yes to the dependency (E4) and P9 wait for the
maintainer.

## Out of scope

- Printed circuit boards (Gerber, Excellon, a height map): a milestone of their own, later
- 3D reliefs, V-carving with a changing depth, adaptive (trochoidal) paths
- A simulation of the removed material
- An automatic change of the tool, homing
- A library of materials (milestone 9)

## Notes for later milestones
