# Rezik

Rezik prepares jobs for a diode laser, a cutting plotter and a CNC mill and sends them to the machine:
import a drawing or an image, arrange it, say what each layer does, and cut.

**Status: 0.3.0, not released yet.** It is for diode lasers with GRBL 1.1, for plotters with HPGL over a
serial line and for mills with GRBL 1.1, and was checked on one machine of each kind (Grbl_ESP32 1.5C,
SeikiTech SK-870T, Two Trees TTC450 Ultra). The Windows installer is built and started by automated
tests and was never tried on a real machine; reports are welcome.

A laser burns and blinds, a plotter moves on its own, and a mill throws chips and dust. Read
[the safety rules](docs/guide.md#safety) before the first cut.

## What it does

- Imports SVG drawings and PNG or JPEG images
- An editor: select, move, resize, turn, mirror, align and distribute, with snapping, basic shapes,
  undo and redo, and projects saved to a file
- A layer cuts along its curves, fills its shapes with lines, or engraves its images in dots or in
  shades of grey
- Controls the machine: jog, set the origin where the head stands, run the outline of the job with the
  laser dark, start, pause and stop, with an explanation of every alarm
- Sets up a machine from the application, with a guide that finds the directions of its axes and its
  scale from a test cut. Several machines are kept, each with its own settings
- A plotter cuts with a drag knife, compensated for the offset of its blade, or draws with a pen; with
  a weeding frame, and long jobs from a roll in panels
- A mill cuts parts out with tabs, cuts holes and pockets, drills and engraves, with the zero of Z set
  by hand or with a probe, and changes its tools by hand in the middle of a job
- English and Slovak

## Install

Download a package from the releases of this repository.

| System | Package | How |
| --- | --- | --- |
| Any Linux | `Rezik_*_amd64.AppImage` | `chmod +x` it and run it |
| Debian, Ubuntu | `Rezik_*_amd64.deb` | `sudo apt install ./Rezik_*_amd64.deb` |
| Fedora | `Rezik-*.x86_64.rpm` | `sudo dnf install ./Rezik-*.x86_64.rpm` |
| Arch, Manjaro, others | `rezik-app-x86_64.tar.gz` | unpack it and run `rezik-app`; needs `webkit2gtk-4.1` and `gtk3` |
| Windows 10 and 11 | `Rezik_*_x64-setup.exe` | run it; Windows warns that it is not signed |

On Linux the user must be allowed to use the serial port of the machine: see
[the guide](docs/guide.md#the-rights-on-the-port).

Then follow [the guide](docs/guide.md) from connecting the machine to the first cut.

## Build from the sources

Needs Rust, Node.js 24, and on Linux the development packages of GTK 3 and WebKitGTK 4.1.

```sh
cargo test --workspace
cd ui && npm ci && npm test && npm run build && cd ..
cargo run --manifest-path ui/src-tauri/Cargo.toml
```

[CONTRIBUTING.md](CONTRIBUTING.md) says how the project is worked on, and
[docs/architecture.md](docs/architecture.md) what was decided and why.

## Licence

MIT OR Apache-2.0, at your choice: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
The program comes with no warranty. A machine that moves and burns is used at your own risk.
