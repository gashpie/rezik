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

## Trying it with no machine

`scripts/dev.sh` opens Rezik with a laser, a mill and a plotter that are made of software. A change in
`ui/src` shows in the open window at once. It keeps its settings in `target/dev`, apart from an installed
Rezik, and never opens a real port.

The fake machines take as long as real ones. What a machine did in its last job is drawn into
`target/dev/laser.svg`, `mill.svg` or `plotter.svg`: the moves that it carried out, as they would lie on its table, with
their size. So the directions, the measures and the order of the cuts can be checked with no machine. The quality of a cut, the
force of a knife, a slipping material and the habits of a particular controller cannot.

## Checks

`scripts/check.sh` runs what CI checks on Linux: the format, the lints, the tests, the UI, and the smoke test, which
drives the real window through the fake machines. It takes about a minute once everything was built, and needs `xvfb-run`.
`scripts/check.sh sim` also runs the tests on grbl-sim, a simulator with the real code of GRBL; it needs `socat`,
git and a C compiler.

## Licence of contributions

Rezik is licensed under MIT OR Apache-2.0. Unless you say otherwise, what you contribute is licensed
the same way, without any further terms.
