# Rezik

Rezik prepares jobs for a diode laser, a cutting plotter and a CNC mill and sends them to the machine:
import a drawing or an image, arrange it, say what each layer does, and cut.

![The window of Rezik with a job for the mill: the layers at the left, the drawing in the middle, the machine at the right](docs/design/window.png)

**Status: 0.7.0.** It is for diode lasers with GRBL 1.1, for plotters with HPGL over a
serial line and for mills with GRBL 1.1, and was checked on one machine of each kind (Grbl_ESP32 1.5C,
SeikiTech SK-870T, Two Trees TTC450 Ultra). The Windows installer is built and started by automated
tests and was never tried on a real machine; reports are welcome.

A laser burns and blinds, a plotter moves on its own, and a mill throws chips and dust. Read
[the safety rules](docs/guide.md#safety) before the first cut.

## What it does

- Imports SVG and DXF drawings and PNG or JPEG images, and writes texts in the fonts of the computer
- An editor: select, move, resize, turn, mirror, copy in a grid, align and distribute, with snapping, basic shapes,
  undo and redo, and projects saved to a file
- A layer cuts along its curves, with the width of the beam made up for, lead-ins and tabs; fills its shapes with lines or
  rings, or engraves its images in dots or in shades of grey
- Controls the machine: jog, set the origin where the head stands, run the outline of the job with the
  laser dark, start, pause and stop, change the speed while it runs, with an explanation of every alarm. A job that was
  broken off goes on from where it ended
- Sets up a machine from the application, with a guide that finds the directions of its axes and its
  scale from a test cut. Several machines are kept, each with its own settings
- A plotter cuts with a drag knife, compensated for the offset of its blade, or draws with a pen; with
  a weeding frame, and long jobs from a roll in panels. It cuts around a print by four marks on the sheet
- A mill cuts parts out with tabs, cuts holes and pockets, drills, engraves and carves with a V bit, with the zero of Z set
  by hand or with a probe, and changes its tools by hand in the middle of a job
- Lays parts out on a sheet or a roll so that little of it is wasted, as many pieces as you want, with the
  gap between them kept
- Keeps a library of materials for each machine: values that work, chosen by their name, and found by a test of the material
- Drives a machine on another computer of the home network, for example on a Raspberry Pi
- English and Slovak

## Install

Download two packages from the releases of this repository: the server for the computer that the machine is
plugged into, and the application for the one you draw on. They may be the same computer.

The server, `rezik-server`:

| System | Package | How |
| --- | --- | --- |
| Debian, Ubuntu, Raspberry Pi OS | `rezik-server_*_amd64.deb`, `_arm64.deb`, `_armhf.deb` | `sudo apt install ./rezik-server_*.deb` |
| Any other Linux with systemd | `rezik-server-x86_64.tar.gz`, `-aarch64`, `-armv7` | unpack it and run `sudo ./install.sh` |
| Windows 10 and 11 | `rezik-server-windows-x86_64.zip` | unpack it and run `install.ps1` as administrator |

The application:

| System | Package | How |
| --- | --- | --- |
| Any Linux | `Rezik_*_amd64.AppImage` | `chmod +x` it and run it |
| Debian, Ubuntu | `Rezik_*_amd64.deb` | `sudo apt install ./Rezik_*_amd64.deb` |
| Fedora | `Rezik-*.x86_64.rpm` | `sudo dnf install ./Rezik-*.x86_64.rpm` |
| Arch, Manjaro, others | `rezik-app-x86_64.tar.gz` | unpack it and run `rezik-app`; needs `webkit2gtk-4.1` and `gtk3` |
| Windows 10 and 11 | `Rezik_*_x64-setup.exe` | run it; Windows warns that it is not signed |

How to reach a machine on another computer of the home network is in
[the guide](docs/guide.md#a-machine-on-another-computer).

Then follow [the guide](docs/guide.md) from connecting the machine to the first cut.

## Build from the sources

Needs Rust, Node.js 24, and on Linux the development packages of GTK 3 and WebKitGTK 4.1.

```sh
scripts/dev.sh      # opens it with three machines made of software, no real one is needed
scripts/check.sh    # all the tests; needs xvfb-run
```

[CONTRIBUTING.md](CONTRIBUTING.md) says how the project is worked on, and
[docs/architecture.md](docs/architecture.md) what was decided and why.

## Licence

MIT OR Apache-2.0, at your choice: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
The program comes with no warranty. A machine that moves and burns is used at your own risk.
