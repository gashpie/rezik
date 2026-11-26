# Milestone 2 acceptance: the first cut on the real laser

Done by the maintainer, on the real laser, with the application. Fill in every `___`. The milestone is
done when part 9 passes.

The laser is Grbl_ESP32 `1.5C.20220217` (see `docs/machines/laser.md`): diode, no homing, no limit
switches, no air assist, `$30=1000`, `$32=1` (laser mode), a table of 810 × 460 mm.

| | |
| --- | --- |
| Date | 2026-11-26 |
| Archive (date of the CI run, or the commit) | `e89d856`, CI run `Package` 44287669816 |
| Computer of the laser (`uname -srm`, glibc) | Manjaro Linux, x86-64, NVIDIA card `10de:128b` (exact `uname` and glibc not recorded) |
| Material used for the tests | paper |

## 1. Rules of safety (read before part 2)

- **Eye protection** for the wavelength of the diode, on everybody who is near the laser, from the first
  step to the last. Even a dark run can become a lit one by a mistake.
- Cut only **scrap**, fixed to the table. Keep water or an extinguisher at hand. Never leave the laser alone.
- Know where the **power switch of the machine** is and keep a hand near it. The Stop button of the
  application is a soft stop that goes over the same USB line, so it is **not an emergency stop**. If the
  line is broken, it does nothing (part 8 shows what then happens).
- The job starts **where the head stands**: the top-left corner of the drawing (the cross in the preview) is
  the head. Until part 5 tells which way the drawing goes, **park the head with at least 120 mm of free
  table to the right, to the left, to the front and to the back of it.**
- Start with a **low power** (3 to 5 %) and raise it only on scrap, and only a little.

## 2. Preparation

1. Get the archive: `gh workflow run package.yml`, then `gh run download` (or build it on the laser
   computer with `scripts/package-app.sh`, which needs `rust`, `nodejs`, `npm`, `webkit2gtk-4.1` and `gtk3`).
2. Unpack it on the laser computer and go into the folder.
3. `./check-app.sh /dev/ttyUSB1` (or the port you have). It only looks, and says what is missing. Solve every
   `PROBLEM` and run it again until it says "Everything is in order." The usual ones: `sudo pacman -S
   webkit2gtk-4.1 gtk3`, and `sudo usermod -aG uucp $USER` followed by a new login for the serial port.
4. `mkdir -p ~/.config/org.vojeto.app && cp vojeto.example.toml ~/.config/org.vojeto.app/vojeto.toml`, and
   put your port in it.
5. `./vojeto-app`. The window of Vojeto opens.

Record: problems met and how they were solved: the window of WebKitGTK could not draw on the NVIDIA card
(`KMS: DRM_IOCTL_MODE_CREATE_DUMB failed`, `Failed to create GBM buffer of size 1000x700`). Solved with
`WEBKIT_DISABLE_DMABUF_RENDERER=1`, which the `run.sh` on the laser computer now sets. The configuration was
passed with `VOJETO_CONFIG` from the folder of the archive instead of `~/.config`.

## 3. Connecting without a move

**Do** Choose the port, press Connect. Do not press anything else.
**Expect** "Connected to <port> (1.5C.20220217)". The state is Alarm or Door, as the laser powers up
(see `docs/machines/laser.md`). The head does **not** move. Start is not possible. If the machine is locked, "The
machine is locked" and the button Unlock appear.
Then press **Unlock** with the head free. **Expect** the state to go to Idle after a few seconds (inside, the
laser goes alarm, `$X`, door state, soft reset, idle). The head does not move.

| Record | |
| --- | --- |
| Version shown | `1.5C.20220217` |
| State right after Connect | Alarm |
| Was Start possible in that state? (it must not be) | no, Start was disabled |
| State after Unlock, and how long it took | Idle (time not recorded) |
| Did the head move at any point? | no |

## 4. A dark run: the motion with no light

**Do** Open `samples/orientation.svg` (a letter F of 30 × 40 mm). Switch on the layer `orientation`, power **0**,
speed 600, passes 1. Prepare the job, press Start, and confirm.
**Expect** The head moves along the F, and the laser stays **dark** (power 0 is `S0`; the tests of `post`
prove that no `S` above 0 is sent). Nothing is marked.

In the order of the job, in the directions of the drawing: the head first goes **down** 40 mm (without
cutting), then **up** 40 mm (the stem), then **right** 30 mm (the top bar), then back to the stem and
**right** 22 mm (the middle bar).

| Record, looking at the table from where you stand | |
| --- | --- |
| First move (drawing: down 40 mm) went | **back** (away from the operator) |
| Move along the top bar (drawing: right 30 mm) went | **right** |
| Did any light come out? (must not) | no, the laser stayed dark |
| State at the end | Idle |

## 5. The directions of the axes

**Do** Put scrap under the head, park it with room (rule in part 1), and cut the same F with a power of
**3 to 5 %** (raise it on the scrap until the mark is visible and does not burn through).
**Expect** the F as in the preview, with the corner of the stem in the place where the head stood:

```
as in the preview:        upside down:           mirrored:
+--------------+          |                      +--------------+
|                         |                                     |
+---------+               +---------+                  +--------+
|                         |                                     |
|                         +--------------+                      |
|                                                               |
```

| What you see | What to set in `[machine.profile]` |
| --- | --- |
| F as in the preview | nothing |
| bars at the bottom, stem up (upside down) | `invert_y = true` |
| bars to the left (mirrored left to right) | `invert_x = true` |
| turned by a quarter | `swap_xy = true`, then look again (it may need an inversion too) |

After a change, **close the application and start it again**, and cut the F again on a new place, until it
is as in the preview. With an inversion the drawing goes to the other side of the head, so look at the room.

Record the final lines of the profile: the F came out **upside down**, as the dark run had shown. After
`invert_y = true` it was as in the preview. Power 10 % on paper (3 to 5 % was too little to see on it).

## 6. The size

**Do** Open `samples/rectangle-100x50.svg` (100 mm in X, 50 mm in Y with `swap_xy = false`). Cut it at the same
low power on scrap. Measure the two sides with a caliper, outer edge to outer edge, at three places, and take
the average.
The scale belongs to the **axes of the machine**, after the swap and the inversion. With `swap_xy = false` the
100 mm side lies along X and the 50 mm side along Y.

`scale = nominal size / measured size`. For example 100 mm that measures 99.2 mm is `scale_x = 100 / 99.2 =
1.0081`. Put the numbers into `scale_x` and `scale_y`, restart the application and cut again on a new place.

| | nominal | measured, first cut | scale | measured, after the scale |
| --- | --- | --- | --- | --- |
| X | 100 mm | 99.77 mm | 1.0023 (not set) | not cut again |
| Y | 50 mm | 49.76 mm | 1.0048 (not set) | not cut again |

Accepted when both sides are within **0.5 mm** of the nominal size (suggested: 0.5 mm in 100 mm).
Final `scale_x` = **1.0**, `scale_y` = **1.0**: both sides are within the tolerance, so the maintainer kept the
scale. Measured with a caliper on paper.

## 7. Pause, Resume and Stop on the machine

Use scrap, a power of 3 to 5 % and a speed of 300 mm/min, so that there is time to press. Cut
`rectangle-100x50.svg`.

| Do | Expect | Record |
| --- | --- | --- |
| After about 5 s press **Pause** | the head stops, the state is Hold, the laser makes no burning dot (laser mode `$32=1` gives no power while the head stands) | no dot |
| Wait 10 s, press **Resume** | the cut goes on and the job finishes | yes, the job ran to its end |
| Start again and after about 5 s press **Stop** | the head stops at once and the **laser goes dark**, the state goes to Idle, the job shows "Stopped" | the head stopped and the laser went dark at once (not timed), state Idle |
| Start a short job once more | it runs (the machine is usable after Stop) | it ran |
| Start, press **Pause**, then **Stop** | the same as above (this is the open question of P2: `M5` is not sent in a hold, the soft reset must switch the laser off) | yes, the same as Stop in a cut: dark, Idle |
| In the state Alarm or Door (switch the laser off and on, connect) try Start | it is not possible | not possible (seen in part 3, in Alarm) |

Record anything that is not as expected: nothing. Speed and power of these runs were not recorded.

## 8. A cable pulled out in the middle of a job

This is the dangerous one: keep the hand at the power switch, a power of 3 %, and a slow speed on scrap.
**Do** Start a job and, after about 5 s, **pull the USB cable out**.
**Expect** The application says "The machine is lost" within 5 s, the buttons for the machine can no longer be
pressed, and Start is not possible.

| Record | |
| --- | --- |
| Seconds until the message | at once. The job showed "Failed: cannot read from the port: Broken pipe" |
| What did the laser do: stopped / went on with the moves it already had / stayed lit | **went on with the moves it already had**: the whole rectangle (4 cutting lines) was already in the machine, so it was cut to the end. The laser did not stay lit. |
| Did you have to use the power switch? | not recorded |
| After the cable is back: Connect, the state, Unlock if needed, a short job | not recorded |

## 9. The result: a square of a known size

**Do** With the calibrated profile cut a square of a known size from the application (a square drawing of
50 mm, or the rectangle) three times, in different places of the table. Measure each.

| | nominal X | measured X | nominal Y | measured Y |
| --- | --- | --- | --- | --- |
| 1, right side of the table | 100 mm | not measured, looked right | 50 mm | not measured, looked right |
| 2, left side of the table | 100 mm | not measured, looked right | 50 mm | not measured, looked right |
| 3 | not cut | | | |

**Passed** when every measured size is within the accepted difference of part 6: **yes**, on the measurement of
part 6 (99.77 × 49.76 mm for 100 × 50 mm, within 0.5 mm), which the maintainer chose to stand for this part. The
two cuts of this part, on the right and on the left of the table, were looked at and not measured.

## 10. Finish

- The final `vojeto.toml` (its settings without the comments, read from the laser computer):

  ```toml
  [machine]
  port = "/dev/ttyUSB1"
  baud = 115200

  [machine.profile]
  power_max = 1000
  invert_y = true
  ```
- Findings to fix or to take into milestones 3 and 4 (for example, a laser that does not go dark on Stop):
  1. On an NVIDIA card the window stays empty unless `WEBKIT_DISABLE_DMABUF_RENDERER=1` is set. The package
     should set it (in a start script, or the application itself on Linux). Done after the run: the
     application sets it on Linux when it finds an NVIDIA display controller and the variable is not set
     (`ui/src-tauri/src/graphics.rs`).
  2. A pulled cable shows as a failed job ("cannot read from the port: Broken pipe"). The text that the
     checklist expected, "The machine is lost", was not reported; check that the panel of the machine says it too.
     Checked after the run: the server reports the lost machine and the failed job with the same reason
     (`crates/server/tests/server.rs`), and the smoke test sees "The machine is lost" in the panel of the
     machine of the real interface (`ui/src/smoke.ts`).
  3. Not tested: a pulled cable during a job that does not fit into the machine. By the design the machine
     should cut what it already has (at most 128 bytes of lines plus its planner), stop, and stay dark because
     `M4` gives no power to a head that stands, but it does not get its final `M5`. To be tried with a drawing
     of many short segments.
  4. Y was 0.48 % short and X 0.23 %, measured on paper. Measure again on a stiff material before the scale
     is changed.
  5. 3 to 5 % was too little to mark paper; 10 % was used.
- Signed (date, name): 2026-11-26, ___
