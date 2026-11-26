# Working on Rezik

- Read [docs/architecture.md](docs/architecture.md) first: it holds the decisions that cannot be
  read from the code. The work is planned in milestones, one spec each, in `docs/milestones/`.
- English everywhere: code, comments, commit messages, documentation. Texts of the UI are English in
  the sources; other languages are translations in `ui/src/locales/`.
- Commit messages follow Conventional Commits (`feat:`, `fix:`, `docs:`, `test:`, `build:`).
- **No GPL-licensed dependency and no code copied from a GPL project.** Ask in an issue before you
  add any dependency, and name its licence. `about.toml` lists the licences that are accepted.
- **Tests never open a real serial port.** They use the fake GRBL device (`crates/machine/src/fake.rs`)
  or the simulator. A change of the machine code comes with a test on the fake device.
- A change of a snapshot (toolpaths, G-code, the protocol types) is made with `UPDATE_SNAPSHOTS=1`,
  read as a diff, and explained in the commit.

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd ui && npm ci && npm test && npm run build && cd ..
cargo test --manifest-path ui/src-tauri/Cargo.toml
```

The smoke test drives the real window through the fake machine. It needs `xvfb-run`:

```sh
cargo build --manifest-path ui/src-tauri/Cargo.toml
REZIK_MODE=smoke xvfb-run -a ui/src-tauri/target/debug/rezik-app
```

## Licence of contributions

Rezik is licensed under MIT OR Apache-2.0. Unless you say otherwise, what you contribute is licensed
the same way, without any further terms.
