# Milestone 4 acceptance: engraving and the finished laser

Done by the maintainer, on the real laser, with the application. Fill in every `___`. The milestone is
done when every part passes or its record is turned into a task.

The laser is Grbl_ESP32 `1.5C.20220217` (see `docs/machines/laser.md`): diode, no homing, no limit
switches, no air assist, `$30=1000`, `$32=1` (laser mode), a table of 810 × 460 mm. Its profile has
`invert_y = true` since the check of milestone 2.

| | |
| --- | --- |
| Date | 2026-11-26 |
| Archive (date of the CI run, or the commit) | Built on the workstation with `scripts/package-app.sh`: commit `8ad857b` at the start, `d36a5ec` from the measurement of part 3 on, `d0db3f2` from part 6 on |
| Material used for the tests | Paper |

## 1. Rules of safety (read before part 2)

- **Eye protection** for the wavelength of the diode, on everybody who is near the laser, from the first
  step to the last.
- Burn only **scrap**, fixed to the table. Keep water or an extinguisher at hand. Never leave the laser alone:
  an engraving takes minutes and wood can catch fire.
- Know where the **power switch of the machine** is and keep a hand near it. The Stop button of the
  application is a soft stop over the USB line, so it is **not an emergency stop**.
- **What is new since milestone 2:** a job no longer starts where the head stands. It starts from the
  **origin**, which you set with "Set origin" where the head stands at that moment. The top-left corner of
  the drawing (the cross in the preview) is the origin. The head **moves to the job on its own** when you
  press Start or Outline, also when it stands somewhere else. Keep the way free.
- An engraving runs the head **2.5 mm past both sides of the image** (the overscan), with the laser dark.
  The table must be free there too.
- The laser has no limit switches: **no homing**. The configuration must not have `homing = true`, and the
  application then has no button for it.
- Start with a **low power** and raise it only on scrap.

## 2. Preparation

1. Get the archive (`gh workflow run package.yml`, then `gh run download`) and unpack it on the laser
   computer. Keep your `rezik.toml` and the `run.sh` with `WEBKIT_DISABLE_DMABUF_RENDERER=1` from milestone 2.
2. `./check-app.sh /dev/ttyUSB1` (or the port you have) until it says "Everything is in order."
3. Start the application and connect as in milestone 2: Connect, then Unlock until the state is Idle.

**Expect** Under the state of the machine: "Move the head to the corner of the sheet and set the origin
there.", the buttons "Set origin" and "Go to origin" (the second one not possible yet), and four arrows
with a step.

| Record | |
| --- | --- |
| The window opens and draws on the NVIDIA card | Yes, the whole check was done in it (with `WEBKIT_DISABLE_DMABUF_RENDERER=1`; it draws on the processor, see part 3) |
| Is there a button for homing? (there must not be) | No, there is none. `check-app.sh` said "Everything is in order." (Linux 6.18.55-1-MANJARO, glibc 2.44; the laser was on `/dev/ttyUSB0` this time, the name changes between restarts) |

## 3. The editor on the laser computer

The editor was checked on the workstation only (milestone 3). Here, on the NVIDIA card:

**Do** `REZIK_MODE=bench-editor:5 ./run.sh` (or the same with `./rezik-app`). It draws 10,000 paths and drags
100 of them for a few seconds, prints its numbers and ends.
**Expect** At least 30 frames per second.

**Do** Start the application, import `samples/orientation.svg`, select it, move it, resize it by a corner
near the grid, undo.
**Expect** As on the workstation. New: while a corner is dragged it **snaps** to the grid and to the edges of
other objects, with the magenta guide.

| Record | |
| --- | --- |
| Frames per second of `bench-editor`, and the 99th percentile | 32.2 fps, p99 32.0 ms, 1 frame of 162 slower than 1/30 s (window 1280 × 820 px, commit `d36a5ec`). Before, with `8ad857b`: 18.3 fps, p99 61.0 ms, a FAIL; fixed by keeping the unselected paths in a bitmap. WebKitGTK draws on the processor here ("MESA-EGL: failed to create dri2 screen"). |
| Moving, resizing with a snap, undo | All work; the corner snaps with the magenta guide |

## 4. Jogging and the origin (laser dark)

**Do** With the state Idle, choose the step 10 mm and click each arrow once. Then the step 1 mm and 0.1 mm.
**Expect** Every click moves the head by the step: ▶ to the right and ◀ to the left **as you look at the drawing
on the table**, ▲ away from you or towards you so that it matches "up" of the drawing as it is cut (the
profile turns the arrows as it turns the drawing). The laser stays dark. The position in the panel changes
by the step.

**Do** Choose 10 mm, **hold** ▶ for about two seconds with free table to the right, and let it go.
**Expect** The head keeps moving while the arrow is held and **stops at once** when it is let go, not at the
end of the steps that were sent.

**Do** Jog the head to the top-left corner of a sheet of scrap and press "Set origin".
**Expect** "The origin is set." and "From the origin: 0.0, 0.0, 0.0 mm". The head does not move.

**Do** Jog away by 30 mm ▶ and 20 mm ▼, then press "Go to origin".
**Expect** "From the origin" follows the jogs (the signs are those of the machine, so ▼ may show as a
negative y), and "Go to origin" brings the head back onto the corner of the sheet, to the eye exactly.

| Record | |
| --- | --- |
| Do the four arrows match the drawing on the table? | Yes |
| Did the held arrow stop at once? How far did it run on? | It stopped at once |
| Did "Go to origin" return to the corner? Error, in mm | Yes, exactly, no error to the eye. "Set origin" said that the origin is set and showed 0.0, 0.0, 0.0 mm, and the head did not move |

## 5. Start needs the origin of this connection

**Do** Press Disconnect and Connect again (Unlock if needed). Import `samples/rectangle-100x50.svg`, switch
its layer on at a low power, press Prepare.
**Expect** Start and Outline are **not** possible, although the machine remembers the origin of part 4: the
application asks for it again in every connection.

**Do** Jog to the corner of the sheet, "Set origin". Press **Outline**.
**Expect** The head runs once around the rectangle of 100 × 50 mm with the **laser dark**, and stops at its
first corner. The job stays "Prepared". The rectangle lies on the sheet where you want it.

**Do** Press Start and confirm. When it has finished, press Start again without touching anything.
**Expect** The rectangle is cut, 100 × 50 mm as in milestone 2, and the second cut lies **exactly on the
first one**: a job is repeated on the same place.

| Record | |
| --- | --- |
| Was Start possible before the origin was set? (it must not be) | No, neither Start nor Outline |
| Was the laser dark during the outline? | Yes, and the head stopped at the first corner |
| Size of the rectangle, in mm | 100 × 50 |
| Does the second cut lie on the first one? | Yes, exactly |

## 6. Engraving an image

**Do** New project. Import `samples/shades-40x20.png`. It comes on the layer `image`, which engraves (10 lines
per mm, "Dots (dithering)", overscan 2.5 mm), 40 × 20 mm. Switch the layer on. Set a power and a speed for your
material (on plywood for a start: 30 %, 3000 mm/min). Set the origin on scrap with at least 5 mm of free table to the
left and to the right of the 40 mm. Prepare, Outline, then Start.
**Expect** 200 lines, back and forth. The left half is an even ramp from dark at the left to light at the
middle; the right half is light in its centre and dark at its corners. No burnt marks beside the image, where the
head turns round. The picture is 40 × 20 mm.

**Do** The same image with "Shades as power", beside the first one.
**Expect** The same picture, in real shades instead of dots.

| Record | |
| --- | --- |
| Material, power and speed that gave a good picture | Paper, 30 %, 3000 mm/min |
| Size of the engraving, in mm | 40 × 20 |
| Are the lines of the two directions in step (no comb at the vertical edges)? If not, by how much | Yes, the vertical edges are straight, no comb (at 3000 mm/min) |
| Marks outside of the image? | None |
| Dots or shades: which is better on this material | Dots: their ramps are nicer and smoother. Shades as power give more contrast and less smooth ramps (paper answers to the power in a narrow range) |
| Time of the job | About 3 to 4 minutes |

If the lines of the two directions are out of step, write by how much: that is the delay of the laser, and
a correction for it becomes a task.

## 7. Filling a text

**Do** New project. Import `samples/letters.svg` (the letters O, A and I as curves). On its layer choose
"Fill the shapes", gap 0.2 mm, angle 0. Engrave it on scrap. Then with the angle 45.
**Expect** The letters are filled with lines; the holes of the O and of the A stay clean. With 45 the lines
are slanted.

| Record | |
| --- | --- |
| Are the holes clean and the edges of the letters sharp? | Yes, the holes are clean and the edges sharp, with the angle 0 and with 45, where the lines are slanted |
| A gap that gives an even fill on this material | 0.2 mm on paper: even, the single lines cannot be seen with the bare eye |

## 8. The order of cutting

**Do** With the letters of part 7 on a fresh place: set the layer back to "Cut along the curves" and cut them
at a low power. Watch the order.
**Expect** The hole of the O is cut before the O around it, and the hole of the A before the A: an inner shape
always comes first, so that it is cut while the sheet still holds it. Between the letters the head takes the
short way.

| Record | |
| --- | --- |
| Was each hole cut before the letter around it? | Yes, both holes before the outlines of their letters |

## 9. A cable pulled out in the middle of a long job

Left open in milestone 2: there the whole drawing was already in the machine when the cable was pulled, and the
machine finished it.

**Do** New project. Import `samples/spiral-long.svg` (a spiral of 720 short lines, about 0.75 m), a low power,
600 mm/min. Set the origin with 60 × 60 mm free, Start. After about 20 seconds **pull the USB cable**. Keep the
hand at the power switch.
**Expect** The application says that the machine is lost, with a reason, and the job has failed. Write down
what the **machine** does: it has no more lines than fit into its buffers, so it should stop within a few
centimetres, and the question is whether the laser stays lit when it stops.

| Record | |
| --- | --- |
| How far did the head go on after the cable was pulled? | It burnt on for a moment (the lines that were already in the machine), then stopped and went dark; the distance was not measured |
| **Did the laser stay lit when the head stopped?** | No, it went dark |
| What the application said | The machine: "The machine is lost: cannot read from the port: Broken pipe". The job: "Failed: cannot read from the port: Broken pipe" (in the Slovak interface the reason stays in English) |
| After connecting again: state, and was Start possible before the origin was set again? | Idle; Start was not possible |

If the laser stays lit when the head stands, switch the machine off at once. That is then the most important
finding of this check.

## 10. Finish

- Findings to fix now, and the ones to take into the next milestone:
  - Fixed during the check: the editor drew 18.3 frames per second on this computer (`d36a5ec`, now 32.2);
    a prepared job did not say why Start was not possible, here the missing
    origin after a restart of the application (`4a122f1`, not yet seen on the laser computer).
  - For later: the name of the port changes between restarts (`/dev/ttyUSB0` or `1`); `/dev/serial/by-id/`
    is described in the example configuration, the configuration of the laser still has the short name.
  - For later: the reason of a lost machine is shown in English and is technical ("cannot read from the
    port: Broken pipe").
  - For later: the editor passes the 30 frames per second with a small margin on this computer, and moving
    or zooming the view of 10,000 paths is not faster than before.
  - For later: on the Wayland session of the workstation the smoke test fails at the outline ("the head
    back at the corner of the job"), while it passes under Xvfb and the outline is right on the real laser.
    The cause is not known. (Found in milestone 5: the test drew a rectangle in pixels, which were other
    millimetres in a window of another size. The application was right.)
  - Not a finding: in part 6 the import dialog seemed to show the SVG files only. It was a mistake of
    the maintainer. The list of file types was taken away for it (`d0db3f2`) and put back after the check
    (`ecbb865`); with it the dialog on the laser computer shows the PNG files too.
  - The maintainer noticed nothing else.
- Values to keep for the laser (power and speed for engraving and for filling on the materials tried):
  paper, 30 %, 3000 mm/min, 10 lines per mm, dots (dithering) rather than shades as power; a fill with a
  gap of 0.2 mm. No correction of the delay of the laser is needed at 3000 mm/min.
- Signed (date, name): 2026-11-26, Ján Gašpar. The answers were given in a conversation at the laser and
  written down by Claude.
