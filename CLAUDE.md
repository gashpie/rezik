# Rezik

Cross-platform application for preparing and sending jobs to a cutting plotter,
a diode laser and a CNC mill. Rust core, Svelte UI, Tauri 2 desktop shell.

## Where things are

- `docs/architecture.md`: decisions and constraints that cannot be read from the code. Read it before any design work.
- `docs/milestones/`: one spec per milestone. Current milestone: `m11-functions.md`.
- `docs/experiments/`: written conclusions of experiments, one file per experiment.

## Commands

- Try the application with no machine: `scripts/dev.sh` (three fake machines; a change in `ui/src` shows at once;
  what a machine did in its last job is drawn into `target/dev/<laser|mill|plotter>.svg`)
- All checks of CI for Linux in about a minute: `scripts/check.sh` (`scripts/check.sh sim` also runs grbl-sim). Run it before
  every commit; a push need not wait for CI
- Build: `cargo build --workspace`
- Test: `cargo test --workspace`
- One test: `cargo test -p <crate> <test_name>`
- Lint: `cargo clippy --workspace --all-targets -- -D warnings`
- Format check: `cargo fmt --all -- --check`
- Toolpath regression tests: `cargo test -p cam --test regression`. The samples are in
  `crates/cam/tests/samples/<name>/` (`input.svg`, `operations.json`, `expected.txt`). To change an
  expected file after a deliberate change of the output: `UPDATE_SNAPSHOTS=1 cargo test -p cam --test regression`
  (refused in CI), read the `git diff`, and say in the commit why it changed
- G-code regression tests: `cargo test -p post --test regression` (expected files in `crates/post/tests/expected/`,
  made from the samples of `cam`). The same rule applies to a changed expected file: `UPDATE_SNAPSHOTS=1`,
  read the `git diff`, say why it changed
- UI test and build: `cd ui && npm ci && npm test && npm run build`
- Desktop shell (its own Cargo workspace in `ui/src-tauri`, so `--workspace` does not build it):
  `cargo test --manifest-path ui/src-tauri/Cargo.toml`
- Application for another computer (release build and archive): `scripts/package-app.sh`; the same as a manual CI run: `gh workflow run package.yml`
- Packages of a release (AppImage, .deb, .rpm; the installer for Windows only in CI): `scripts/third-party-licenses.sh`
  (needs `cargo install cargo-about --locked --features cli`), then in `ui/`:
  `npx tauri build --bundles appimage,deb,rpm --config src-tauri/tauri.release.conf.json`. The same and a try of every
  package, without a release: `gh workflow run release.yml`. A tag `v*` makes a draft release; tags are pushed by the maintainer
- Measurement of the editor (10,000 paths, 100 dragged, at least 30 fps): `REZIK_MODE=bench-editor:5 xvfb-run -a ui/src-tauri/target/debug/rezik-app`
- In a Wayland session put `env -u WAYLAND_DISPLAY GDK_BACKEND=x11` before both `xvfb-run` commands here, or the
  window opens on the real screen instead of the virtual one
- Smoke test (UI calls the core, needs `xvfb-run` and the built `ui/dist`):
  `cargo build -p server && cargo build --manifest-path ui/src-tauri/Cargo.toml && scripts/smoke.sh target/debug/rezik-server xvfb-run -a ui/src-tauri/target/debug/rezik-app`

## How to work

- Work on one work package from the current milestone spec at a time.
- Every package has a "Verified by" check. Turn it into an automated test first whenever that is possible.
- When a package is done, tick it in the milestone spec and show the command you ran with its output.
- If a toolpath regression snapshot changes, say so and explain why. Never update snapshots silently.

## Rules

- English everywhere: code, comments, commit messages, documentation. UI source strings are English; Slovak is a translation.
- The core works in millimetres.
- Never open a real serial port and never send anything to a real machine. Use the fake GRBL device or the simulator. Runs on real hardware are done by the maintainer.
- No GPL-licensed dependencies and no code copied from GPL projects. The project licence is MIT OR Apache-2.0.
  GPL programs are allowed only as external test tools that are built outside the repo and never linked (grbl-sim, socat).
- Ask before adding a dependency, and state its licence.
- The UI calls the core only through the single core-call layer. Components never call Tauri commands directly.
- The UI never talks to a machine driver directly, only through the server protocol.
