# Milestone 5: First public release

## Goal

A stranger with a diode laser on GRBL downloads Rezik 0.1.0, installs it, sets up the machine
without editing a file, and cuts a first drawing by following the guide.

## Done when

- CI proves it: the settings of the machine and the calibration guide on the fake device, and
  every package built and started in the smoke test, and
- a tag makes a draft release on GitHub with the packages, and
- the maintainer has gone through `docs/acceptance/m5-release.md`: the AppImage installed on the
  laser computer, the calibration guide on the real laser from an empty configuration, and the
  guide read the way a stranger reads it.

## Decisions made for this milestone

- **The licence is MIT OR Apache-2.0** for the whole repository (chosen by the maintainer on
  2026-11-26). The rule "no GPL dependencies" stays for good. The packages carry a list of the
  licences of the dependencies.
- **The settings of the machine belong to the server.** The UI reads and changes them through the
  protocol only (version 3 of the protocol), and the server writes them into the same `rezik.toml`
  that it read. Comments written by hand are lost when the application saves; the head of the file
  says so. Editing the file by hand still works.
- **The calibration guide** cuts a test pattern (a mark of orientation and a rectangle of
  100 × 50 mm) at a low power, asks which picture matches the result and what the rectangle
  measures, and sets the directions of the axes and the scale from the answers. The laser comes on
  only after a confirmation, as with Start. The profile is computed from the answers by a pure
  function of the core.
- **A port has a name that stays.** On Linux the names of `/dev/serial/by-id/` are offered, and
  the chosen port is remembered.
- **The version is 0.1.0**, one for the core, the shell and the UI. A tag `v*` makes a **draft**
  release. Making the repository public, pushing the tag and publishing the draft are done by the
  maintainer.
- **What the release supports:** a diode laser with GRBL 1.1, checked on one machine. Windows is
  built and started in CI and was never tried on a real machine; its installer is not signed.
- **The packages** are made by the bundler of Tauri (AppImage, .deb, .rpm, NSIS). The tar.gz archive
  of `scripts/package-app.sh` stays.

## Work packages

Tick a package when its check passes.

### P1: The licence and the name

- [x] `LICENSE-MIT`, `LICENSE-APACHE`, the `license` fields of every `Cargo.toml` and of
      `ui/package.json`, and the decision in `docs/architecture.md`.
- [x] The name Rezik is checked on GitHub, as a domain and for trademarks (EUIPO, the Slovak office,
      USPTO), with a record in `docs/`. A collision stops the package: the maintainer decides.
      (The check found another Vojeto, and the maintainer renamed the project to Rezik: `docs/name-check.md`.
      The official trademark registers were not searched; that is left to the maintainer.)
- Verified by: a test that every package of both workspaces states the licence; the maintainer reads
  the record of the name.

### P2: The settings of the machine

- [x] Messages of the protocol to read and to change the settings, saved into `rezik.toml`.
- [x] A window in the application: the directions of the axes, the scale, the full power, the speed
      of jogging, homing, the port and its speed.
- [x] A change is possible only while no job runs, and it drops a prepared job, because its G-code
      was made with the old profile.
- Verified by: tests of the server (a change, saved, read again after a restart, refused during a
  job, a prepared job dropped) and the smoke test through the DOM.

### P3: The calibration guide

- [x] The test pattern, the questions, the computed profile, saved through P2.
- Verified by: tests of the computation for all eight orientations and for the scale; on the fake
  device the G-code after a calibration matches the answers; the smoke test.

### P4: Messages that a stranger understands

- [x] The reasons of failures come from the server as codes with a translation: a lost machine, a
      port that cannot be opened, missing rights on the port (with the group `dialout` or `uucp`),
      a port that is in use.
- [x] The list of ports shows the names of `/dev/serial/by-id/`.
- [x] An "About" window with the version and the licences.
- [x] The cause of the smoke test that fails on a Wayland session (found in the check of milestone 4).
- Verified by: tests that no code lacks a text in either language, and a test of the list of ports
  on a temporary directory.

### P5: The packages and the release

- [x] Icons, the bundler of Tauri for AppImage, .deb, .rpm and NSIS.
- [x] The workflow `release.yml`: a tag `v*` builds the packages, their checksums and a draft release.
- [x] The list of the licences of the dependencies in every package.
- Verified by: in CI the AppImage and the installed .deb run the smoke test, the .rpm installs in a
  container of Fedora, and the installer for Windows installs silently and the application runs the
  smoke test on the Windows runner.

### P6: The documentation and the repository

- [x] `README.md`, a guide for the user (installing, the rights on the port, setting up the machine,
      the first cut, engraving, safety), `CHANGELOG.md`, a short `CONTRIBUTING.md`, a template for
      a report of a bug.
- [x] The history of the repository is checked before it becomes public (secrets, private paths
      and names). What is found is reported to the maintainer; nothing is rewritten without consent.
- Verified by: a test that the links and the commands of the README and of the guide point to files
  that exist; the maintainer reads the result of the check of the history.

### P7: The maintainer's check and the release

- [x] Go through `docs/acceptance/m5-release.md`: the AppImage on the laser computer, the
      calibration guide on the real laser from an empty configuration, the guide read as a stranger.
- [x] The repository made public, the tag pushed, the draft published. (Rezik 0.1.0, 2026-11-28.)
- Verified by: the list, filled in.

## Suggested order

This order is a suggestion, not part of the agreed plan.

1. P1 The licence and the name (a collision of the name would change everything after it)
2. P2 The settings, then P3 The calibration guide
3. P4 Messages
4. P5 The packages, then P6 The documentation
5. P7 The maintainer's check and the release

## Out of scope

- Updates on its own, signed packages, macOS
- The plotter and the mill (milestones 6 and 7)
- A web site, telemetry (there is none, and none comes without a decision)
- A switch for the order of cutting, a Slovak translation of the guide

## Notes for later milestones

- Tools for building that are not dependencies of the program need the consent of the maintainer in
  P5, with their licence: `@tauri-apps/cli` (MIT OR Apache-2.0) for the packages, and a tool for the
  list of licences (for example `cargo-about`, MIT OR Apache-2.0). Writing TOML uses `toml`, which the
  server already has.
- P5: a manual run of `release.yml` (2026-11-26, commit `9cb4997`) built every package and tried it: the
  AppImage and the installed .deb ran the smoke test on Ubuntu 22.04, the .rpm installed on Fedora, and
  the installer installed silently on Windows, where the application ran the smoke test too. The draft
  release itself is made only by a tag, which the maintainer pushes, so that step was not run.
- P4: a failure has a kind (`Fault`) only where a user can do something about it: a port that is not
  there, that may not be opened or that is in use, a machine that does not answer, and a line that
  broke. Every other failure stays its message in English. The port on which a machine answered is
  written into the configuration and chosen first the next time. The smoke test failed on a Wayland
  session because of the test and not of the application: it draws a rectangle with the mouse, in pixels,
  and in a tiled window of another size those were other millimetres, so the rectangle came to lie above
  the origin and moved the corner of the job that the test expects. The test now puts the rectangle at a
  place in millimetres, and passes on the Wayland session of the maintainer and under Xvfb.
- The calibration guide (P3) asks for the long and the short side of the rectangle and not for its width
  and height, because a pattern that lies turned by a quarter has them the other way round. A side may
  differ from the drawn one by a factor of 2 at most. The guide was looked at by tests and by the smoke
  test only; how its window and its eight pictures look is first seen by the maintainer in P7.
- From the check of milestone 4: on the laser computer the editor passes 30 frames per second with a
  small margin (32.2), because WebKitGTK draws on the processor there. It is a note, not a package.
