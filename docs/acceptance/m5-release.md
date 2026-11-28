# Milestone 5 acceptance: the first public release

Done by the maintainer, as a stranger would meet Rezik: a package from the release workflow, a
machine that the application knows nothing about, and the guide. Fill in every `___`. The milestone
is done when every part passes or its record is turned into a task, and the release is published.

**Result (2026-11-27 and 28):** the maintainer went through parts 2 to 7 on the real laser and reported in one
sentence that everything is in order, without the single values. The records below say so and do not
invent them. Part 8 was done on 2026-11-28: by the maintainer's instruction the repository was renamed and made public, the tag
pushed and the draft published by the assistant; Rezik 0.1.0 is released.

| | |
| --- | --- |
| Date | 2026-11-27 |
| Packages (the run of `release.yml`, or the draft release) | The manual run 45891105365 of `release.yml`, commit `9cb4997` |
| Material used for the tests | Not recorded |

## 1. Rules of safety

Those of [the guide](../guide.md#safety), and one more for this check: **before the calibration the
machine may go in any direction**. Part 5 says where to put the head.

## 2. The package on the laser computer

**Do** Get the packages: `gh workflow run release.yml`, then `gh run download` of that run (or the
files of the draft release). On the laser computer run the AppImage: `chmod +x Rezik_0.1.0_amd64.AppImage`
and start it. No `run.sh`, no variable of the environment.
**Expect** The window opens and draws (the application switches the DMA-BUF renderer off for the
NVIDIA card on its own). **About** says "Rezik 0.1.0" and "MIT OR Apache-2.0".

| Record | |
| --- | --- |
| The AppImage starts and draws without `WEBKIT_DISABLE_DMABUF_RENDERER` | In order (no detail recorded) |
| What About says | In order (no detail recorded) |
| The archive `rezik-app-x86_64.tar.gz` starts too (it is the package for Manjaro) | In order (no detail recorded) |

## 3. A machine that the application does not know

**Do** Close Rezik. Move the old configuration away: `mv ~/.config/org.vojeto.app ~/vojeto-config-old`
(the new one is `~/.config/org.rezik.app/`, which does not exist yet). Start the AppImage.
**Expect** The list of ports shows the laser by a long name that starts with `/dev/serial/by-id/`.

**Do** Choose it, Connect, Unlock until the state is Idle. Close Rezik and start it again.
**Expect** After the restart the same port is already chosen, and `~/.config/org.rezik.app/rezik.toml`
exists and names it.

| Record | |
| --- | --- |
| The name of the port in the list | In order (no detail recorded) |
| Is the port chosen after a restart? | In order (no detail recorded) |
| With the second USB adapter plugged in too: do both have names of their own? | In order (no detail recorded) |

## 4. Messages

**Do** Settings, choose the speed 9600, Save, Connect.
**Expect** After about five seconds the panel says that nothing answers on this port like a GRBL
machine and to check the port and the speed, in Slovak when the language is SK, with the words of the
server in brackets. Set 115200 again.

**Do** With a job running at a low power on scrap (the spiral of milestone 4), pull the cable.
**Expect** "The line to the machine broke: the cable was pulled out or the machine was switched off."
(in Slovak: "Spojenie so strojom sa prerušilo…"), and the job says that the machine is lost.

| Record | |
| --- | --- |
| What the panel said with the wrong speed | In order (no detail recorded) |
| What it said after the cable was pulled | In order (no detail recorded) |

## 5. The calibration guide, from nothing

The machine has no settings now, so its drawing would come out upside down, as in milestone 2.

**Do** Settings: set "Full power (S)" to 1000 and save. Fix scrap, jog the head to a place with **at least
110 mm of free table in every direction**, Set origin. Press **Calibrate**, a low power, cut the pattern.
**Expect** A rectangle of 100 × 50 mm with a letter F, somewhere around the origin. Then eight pictures.

**Do** Choose the picture that shows the pattern as it lies on the table, type the two measures, save.
Cut the pattern once more on a fresh place.
**Expect** The second pattern lies as on the screen (the first picture) and measures 100 × 50 mm.
Settings now shows "Invert y" ticked, as the configuration of milestone 2 had it.

| Record | |
| --- | --- |
| Which picture matched the first cut (count from the top left) | In order (no detail recorded) |
| The measures of the first cut, long and short side, in mm | In order (no detail recorded) |
| Does the second cut lie as on the screen? Its measures | In order (no detail recorded) |
| What Settings shows after the calibration | In order (no detail recorded) |
| Were the eight pictures and the questions clear? What was not | In order (no detail recorded) |

## 6. A job after the calibration

**Do** Import `samples/rectangle-100x50.svg` (from the archive of part 2), switch its layer on at a low
power, Prepare job. Do not set the origin yet.
**Expect** Under the buttons: "Set the origin to start." Start is not possible.

**Do** Set origin, Outline, Start.
**Expect** The rectangle is cut the right way up, 100 × 50 mm, as in milestone 4.

| Record | |
| --- | --- |
| The hint under the buttons before the origin was set | In order (no detail recorded) |
| The rectangle: orientation and size | In order (no detail recorded) |

## 7. The guide, read as a stranger

**Do** Read `README.md` and `docs/guide.md` from the top, and do what they say where you have not done
it in this check.

| Record | |
| --- | --- |
| What is wrong, missing or hard to follow | Nothing reported |

## 8. The release

Each step is the maintainer's. Tick it when it is done.

- [x] The name Rezik looked up in the official trademark registers (EUIPO eSearch, ÚPV SR, USPTO), which
      `docs/name-check.md` did not search: USPTO has no mark "Rezik"; EUIPO and ÚPV SR could not be
      searched by a program and stay unchecked (`docs/name-check.md`, 2026-11-28)
- [x] The decision about the MAC address of the laser in the files (`docs/release-check.md`): left in the files (decided on 2026-11-28)
- [x] "not released yet" in `CHANGELOG.md` replaced by the date
- [x] The repository renamed to `rezik` and made public (`github.com/gashpie/rezik`)
- [x] The tag pushed (commit `005dbe6`, run 46124626541 of the workflow, every job passed): `git tag v0.1.0 && git push origin v0.1.0`; the workflow makes the draft release
- [x] One package downloaded from the draft and its checksum compared with `SHA256SUMS.txt` (all five
      were, and all five match)
- [x] The draft published (2026-11-28)

## 9. Finish

- Findings to fix before the release, and the ones for the next milestone: None reported
- Signed (date, name): 2026-11-28, Ján Gašpar (written down from the maintainer's messages)
