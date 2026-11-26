# Milestone 2: First cut on the laser

Estimate: 5 to 8 weeks.

## Goal

A thin slice from an SVG file to the machine. In the desktop application the user opens
an SVG, gives every layer a power, a speed and a number of passes, sees the drawing,
presses Start, and the laser cuts it. Stop stops it.

The server, the GRBL driver, the postprocessor and the protocol exist in a minimal form, and
the application uses them the way a remote client will use them later: the desktop
application embeds the same server and talks to it with the same protocol.

## Done when

- the maintainer has cut a square of a known size on the real laser from the desktop
  application and measured it (the checklist is in `docs/acceptance/m2-first-cut.md`),
- the same job runs from an SVG to the machine through the protocol of the server on the fake
  device and on grbl-sim in CI, without the UI, and
- the real time of every package is written down against its estimate (see "Time"), because
  after this milestone the rest of the plan is rescaled by that ratio.

## Decisions made for this milestone

- **The job starts from where the head stands** (`G91`, relative moves). The laser has no homing,
  and absolute coordinates and a work zero (G54) come in milestone 4.
- **The server talks to a serial port with `serialport` in a thread of its own** for every
  machine, using the streamer of experiment E3. Tokio is spoken to through channels. This
  departs from `architecture.md`, which names `tokio-serial`: the streamer and its tests are
  synchronous, and an async rewrite would add nothing a user can see.
- **Protocol:** control messages are JSON, with types for TypeScript made by `ts-rs`. A toolpath is
  sent as a binary frame in the format of `toolpath` (`to_bytes`), which is made for it and small
  for an image.
- One job at a time. A job keeps running when the client disconnects.
- The server listens on `127.0.0.1` only, with no login. Pairing and discovery are milestone 8.

## Work packages

Tick a package when its check passes. Write the real time next to it (see "Time").

### P1: Postprocessor and machine profile

- [x] `post` turns a toolpath into G-code for a GRBL laser: a header (`G21`, `G91`, `M4 S0`),
      `Rapid` as `G0`, `Feed` as `G1` with `S` and `F` (modal, written only when they change),
      an end with `M5`.
- [x] Moves are relative, computed from the same rounded absolute positions, so that no error
      adds up over a long job.
- [x] A machine profile (swap and direction of the axes, the calibration scale of X and Y, the
      range of `S`, for example `$30=1000`) is applied as the last step.
- Verified by: snapshot tests of the G-code of the samples of milestone 1 (the same mechanism
  as the regression tests, with the same protection against a silent update).
- Verified by: a run on grbl-sim in which every line is accepted and the head ends where the
  moves add up to.

### P2: GRBL driver

- [x] The streamer and `prepare` of `machine::stream` become a driver: connect, the version from
      `$I`, the state from `?` (Idle, Run, Hold, Alarm, Door) and the position.
- [x] A job in a thread of its own, with pause (`!`), resume (`~`), and **stop in three steps**
      (feed hold, wait until the machine stands, soft reset, which also switches the power off). Whether
      the real laser really goes dark on it is a point of the checklist of P6.
- [x] Events: state, position, progress, finished, error. A lost connection is noticed.
- [x] Unlocking (`$X` and the reset out of the door state) only on an explicit command.
- Verified by: tests on the fake device with faults (an error in the middle of a job, a lost port,
  an alarm, the door state, pause, stop) and a whole job on grbl-sim.
- Verified by: tests of the parsing of `?` reports with the real ones from the log of E3.

### P3: Server and protocol

- [x] `server` with tokio and axum, a WebSocket, and the message types in Rust and in TypeScript:
      list ports, connect, disconnect, upload a job (a binary frame), start, pause, resume, stop,
      the state of the machine and of the job.
- [x] A job goes on when the client disconnects, and a new client is told the current state.
- [x] Configuration and the machine profile from a file. The version of the protocol is in the
      first message.
- Verified by: integration tests with the server in the same process, the fake device and a real
  WebSocket client, including a client that disconnects in the middle of a job.

### P4: The application embeds the server

- [x] The Tauri shell starts the server on `127.0.0.1` on a free port, and the UI gets the address
      through the core-call layer.
- [x] The core commands `svg.import` and `cam.plan` replace the sample `toolpath.roundtrip`.
- [x] A mode with a fake machine, for tests.
- Verified by: the smoke test under xvfb: the UI connects, sends a job to the fake machine and
  waits for its end.

### P5: UI of the first cut

- [x] Open an SVG, a preview (a `Path2D` per layer, see E1), a panel of layers (power, speed,
      passes), a panel of the machine (port, connect, state, position) and a panel of the job
      (Start with a confirmation, Pause, Resume, Stop, progress).
- [x] The client of the protocol is one place, `ui/src/lib/server.ts` (its base, connecting,
      sending, uploading and waiting for a state, exists since P4; P5 adds the stores). All texts
      go through the translation system.
- Verified by: vitest tests of the protocol client with a fake WebSocket and of the stores, and
  the extended smoke test.

### P6: Calibration and the first real cut (maintainer, on real hardware)

- [x] Find out the directions of the axes and the scale of the laser, and write them into the profile.
- [x] Go through the checklist of safety and measuring: park the head, a low power on scrap,
      eye protection, Stop in the middle of a job, pulling out the cable.
- The application for the laser computer (Manjaro) is made by `scripts/package-app.sh` or by the manual workflow
  `package.yml` (`gh workflow run package.yml`, then `gh run download`). It holds `check-app.sh`, an
  example configuration, the test drawings of `docs/acceptance/samples/` and the checklist.
- Verified by: `docs/acceptance/m2-first-cut.md`, filled in with the measured values.

## Suggested order

This order is a suggestion, not part of the agreed plan.

1. P1 Postprocessor and P2 Driver (independent of each other)
2. P3 Server, then the headless test from an SVG to the fake device and grbl-sim
3. P4 Application embeds the server
4. P5 UI
5. P6 Calibration and the first real cut

## Time

Write the real time of a package here when it is done, in the same unit as the estimate
(weeks of work of one developer). The estimate of the milestone is 5 to 8 weeks. After the
milestone, the ratio of the real time to this estimate rescales the rest of the plan.

| Package | Real time |
| --- | --- |
| P1 Postprocessor | |
| P2 Driver | |
| P3 Server | |
| P4 Application embeds the server | |
| P5 UI | |
| P6 Calibration and the first cut | |

## Out of scope

- Editing objects, project files (milestone 3)
- Engraving of images (milestone 4)
- Jogging, the frame and setting the origin in the UI, homing and a guide through alarms beyond
  the unlocking that the laser needs (milestone 4)
- The plotter and the mill (milestones 6 and 7)
- Login, pairing and discovery on the network, a standalone server (milestone 8)
- More than one job in the queue, importing G-code

## Notes for later milestones

- Dependencies approved with P3: `tokio`, `axum`, `ts-rs`, `toml`, and for tests `tokio-tungstenite`
  and `futures-util` (licences in `docs/architecture.md`).
- The reply to `M5` at the end of a job, like the reply to any command that waits for the
  planner, only comes when all the planned motion has finished, and that can be many seconds.
  The driver must not take it for a machine that has stopped answering (found in P1: a job
  of a few lines on a slow runner timed out at the final `M5` while the head was still moving).
- The laser goes alarm, `$X`, door state, soft reset, idle (see `docs/experiments/e3-streaming.md`),
  and the driver has to know it.
