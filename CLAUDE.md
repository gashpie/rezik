# Rezik

Cross-platform application for preparing and sending jobs to a cutting plotter,
a diode laser and a CNC mill. Rust core, Svelte UI, Tauri 2 desktop shell.

## Where things are

- `docs/architecture.md`: decisions and constraints that cannot be read from the code. Read it before any design work.
- `docs/milestones/`: one spec per milestone. Current milestone: `m11-functions.md`.
- `docs/guide.md` and `CHANGELOG.md`: for the user. A change that the user sees goes into both.
- `docs/acceptance/`: what the maintainer checks on the real machines before a release.
- `docs/experiments/`: written conclusions of experiments, one file per experiment.

## Commands

- Try the application with no machine: `scripts/dev.sh` (three fake machines; a change in `ui/src` shows at once;
  what a machine did in its last job is drawn into `target/dev/<laser|mill|plotter>.svg`)
- All checks of CI for Linux in about a minute: `scripts/check.sh` (`scripts/check.sh sim` also runs grbl-sim). Run it before
  every commit; a push need not wait for CI. Build nothing beside `sim`: it measures time and fails on a busy computer.
  The single commands (format, lints, tests, smoke test) are in the script, the logs in `target/check/`
- The desktop shell is its own Cargo workspace in `ui/src-tauri`: `--workspace` and `cargo fmt --all` leave it out, so it needs
  `--manifest-path ui/src-tauri/Cargo.toml`. It has the page built in: after `npm run build` do
  `touch ui/src-tauri/build.rs` before building it, or the window shows the old page
- In a Wayland session put `env -u WAYLAND_DISPLAY GDK_BACKEND=x11` before `xvfb-run`, or the window opens on the real
  screen instead of the virtual one
- Snapshots: `cargo test -p cam --test regression` (toolpaths; samples in `crates/cam/tests/samples/<name>/`) and
  `cargo test -p post --test regression` (G-code made from the same samples). After a deliberate change of the output run it
  with `UPDATE_SNAPSHOTS=1` (refused in CI), read the `git diff`, and say in the commit why it changed
- `ui/src/lib/protocol.ts` is generated from `crates/server/src/protocol.rs`:
  `UPDATE_SNAPSHOTS=1 cargo test -p server --test protocol`. The updating run fails on purpose, the next one without it must pass
- Measurement of the editor (at least 30 fps): `REZIK_MODE=bench-editor:5 xvfb-run -a ui/src-tauri/target/debug/rezik-app`
- Packages to try, without a release: `gh workflow run release.yml`, for one computer `scripts/package-app.sh`. A tag `v*` makes
  a draft release; tags are pushed by the maintainer

## How to work

- Work on one work package from the current milestone spec at a time.
- Every package has a "Verified by" check. Turn it into an automated test first whenever that is possible.
- When a package is done, tick it in the milestone spec and show the command you ran with its output.
- If a snapshot changes, say so and explain why. Never update snapshots silently.

## Rules

- English everywhere: code, comments, commit messages, documentation. UI source strings are English; Slovak is a translation.
- The core works in millimetres.
- Never open a real serial port and never send anything to a real machine. Use the fake GRBL device or the simulator. Runs on real hardware are done by the maintainer.
- No GPL-licensed dependencies and no code copied from GPL projects. The project licence is MIT OR Apache-2.0.
  GPL programs are allowed only as external test tools that are built outside the repo and never linked (grbl-sim, socat).
- A mistake of the user or in the configuration never ends the application: show it in the window. An unknown key in the
  configuration is ignored.
- Ask before adding a dependency, and state its licence.
- The UI calls the core only through the single core-call layer. Components never call Tauri commands directly.
- The UI never talks to a machine driver directly, only through the server protocol.
