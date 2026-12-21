# Milestone 6 acceptance: the plotter

Done by the maintainer on the real plotter (SeikiTech SK-870T) and, shortly, on the laser. Nothing in
this list was ever tried on a real plotter: the application was built against a plotter made of
software, from what the configuration and the log of Plotcut say about the machine
(`docs/machines/plotter.md`). Fill in every `___`. The milestone is done when every part passes or its
record is turned into a task, and Rezik 0.2.0 is released.

| | |
| --- | --- |
| Date | 2026-12-21 |
| Packages (the run of `release.yml`) | The AppImage of run 46391512251 (`a42be21`) for part 2; then the application built from the same commits (`rezik-app`), the last of `c90b6cf` for part 14 |
| Material, pen and knife used | Paper from the roll and a pen; foil and the drag knife of the plotter |

## 1. Rules of safety

Those of [the guide](../guide.md#safety). For this check also:

- **Start with a pen on paper**, not with the knife: a pen shows what the plotter does and ruins nothing.
- **Stop in the application does not stop the plotter at once.** Keep a hand near its switch during
  the first jobs.
- The first job shows whether the pace is right. If the plotter draws garbage, switch it off.

## 2. The package and the old configuration

**Do** On the computer at the machines start `Rezik_0.2.0_amd64.AppImage` (or the archive). The
configuration of 0.1.0 is there from the last check (`~/.config/org.rezik.app/rezik.toml`).
**Expect** The window opens. **About** says "Rezik 0.2.0". The list at the top of the panel
**Machine** has one machine, "Laser", with the settings of before (Invert y ticked).

| Record | |
| --- | --- |
| What About says | The window opened; "Rezik 0.2.0" (the AppImage) |
| The machines in the list, and the settings of the laser | Laser and Plotter: the plotter was added by the maintainer earlier, when trying the application. Invert y ticked, as before |

## 3. The laser, as before

**Do** Connect the laser, Unlock, set the origin, open a project that was saved with 0.1.0 (or import
`samples/rectangle-100x50.svg`), Prepare job, Outline, Start at a low power on scrap.
**Expect** Everything as in milestone 5: the outline, the cut the right way up, 100 × 50 mm. Saving
the project and opening it again works. Disconnect.

| Record | |
| --- | --- |
| The laser cuts as before | Yes: the rectangle cut the right way up, 100 × 50 mm, as in milestone 5 |
| A project of 0.1.0 opens, and saves | Yes: `crates/doc/tests/projects/version-2.rezik` (the format of 0.1.0; the maintainer had no project of their own) opened, was saved under another name and opened again the same |

## 4. The plotter is set up

**Do** Settings, **Add: Plotter (HPGL)**. Choose its port, the speed of the line 9600, and type the
speed of the head that the panel of the plotter shows, in mm/s (4 inches per second is 101.6; type
100). Save. The list of machines now has two, and the plotter is chosen.
**Expect** `rezik.toml` has two `[[machines]]`.

**Do** Switch the plotter on, load paper, put a pen in. Press **Connect**.
**Expect** The state is Idle at once. **The plotter does not move and nothing is sent.** The panel
shows no arrows, no origin and no Unlock, and says to use the panel of the plotter.

| Record | |
| --- | --- |
| The speed on the panel of the plotter, and what was typed | 100 mm/s on the panel, 100 in Rezik |
| The name of the port in the list | `/dev/ttyUSB0` |
| Does anything move at Connect? | No. The state is Idle at once, and the panel shows no arrows |

## 5. The first job, with a pen

**Do** Import `samples/rectangle-100x50.svg`. In **Layers** the layer shows a tool: choose **Pen**,
switch the layer on. Set the origin on the panel of the plotter with 120 mm of paper free in both
directions. **Prepare job**, then **Outline**.
**Expect** The head runs around a rectangle with the pen up and comes back.

**Do** **Start**, confirm.
**Expect** One rectangle, drawn once, with closed corners, and the pen is up at the end. The plotter
moves evenly, with no stops in the middle of a line and no garbage. Before the calibration it may lie
turned by a quarter and be a little too small.

| Record | |
| --- | --- |
| The outline: the pen stays up, and where it goes | The pen stayed up; the head went around the rectangle and came back |
| The drawing: one clean rectangle? Its size, long and short side, in mm | One clean rectangle, drawn once. About 102 × 51 mm before the calibration: the plotter moves 1/0.978593 = 1.022 times what it is told, which is why Plotcut had the scale 0.978593 |
| How it lies compared with the screen | The long side as on the screen. A rectangle cannot show a mirror; the pattern with the letter F of part 6 does |
| Is the pen up after the job? Where does the head stand? | Up; the head stands at 0,0, where the rectangle starts and ends |

## 6. The calibration guide

**Do** **Calibrate**: the steps for a plotter (no power to choose). Leave the long side of the
pattern at 100 mm, draw the pattern, choose the picture by how the letter F lies, type the two
measures, save.
**Expect** The directions are right now; the scale is only rough, because the pattern is small.

**Do** Calibrate again with the long side of the pattern **400 mm** (or the largest that the paper
holds; the guide says the room that it needs). Type the two measures, save, and draw it once more on
fresh paper.
**Expect** The last pattern lies as on the screen and measures what was drawn, 400 × 200 mm.
Settings shows **Swap x and y** ticked and both scales near **0.9786**, the values that Plotcut had.

| Record | |
| --- | --- |
| Which picture matched (count from the top left) | The third of the first row: the pattern upside down (mirrored top to bottom) |
| The measures of the first pattern (100 × 50) | 101.2 × 50.59 mm |
| The size of the large pattern, and its measures | 400 mm (400 × 200 drawn), measured 402.2 × 201.1 mm, after the calibration with the first pattern |
| The last pattern: how it lies, its measures | As on the screen, 400 × 200 mm. The scale of Rezik, 0.9827, is right for this plotter, not the 0.978593 of Plotcut |
| What Settings shows after the calibration (swap, invert, the two scales) | Swap x and y, Invert x and Invert y all ticked; both scales 0.9827 (Plotcut had 0.978593, 0.4 % less) |
| Was the sentence about the letter F and the dot clear? | Yes |

## 7. The knife and its offset

**Do** Put the knife in and load foil. Draw a square of 10 mm in the editor, choose **Knife** for its
layer. Cut it with the offset 0 (as it is). Then set **Offset of the knife** to 0.25 mm and
**Overcut** to 0.5 mm in Settings, prepare the job again and cut the square beside the first.
**Expect** With 0 the corners are a little round and the square may not be closed. With the offset
the corners are sharp and the square comes out of the foil. If the corners have hooks, the offset is
too large; try 0.15 to 0.4 until they are sharp.

| Record | |
| --- | --- |
| The corners with the offset 0 | The square is closed. As seen on the foil: top left a small hook, top right round, bottom left round, bottom right a small hook |
| The offset that gives sharp corners | 0.25 (overcut 0.5): top right and bottom left sharp, top left and bottom right round. At 0.35 the same: top right and bottom left sharp with no hook, top left and bottom right still round. The corners differ in diagonal pairs at every offset, and the round pair does not change with the offset. Those are the corners where the axis that moves along the top and bottom edge starts again in the other direction, so the likely cause is play (backlash) in that axis of the plotter, which no offset of the blade can make up for. Offset 0.25 to 0.35 is right for the blade; the round pair is a finding |
| Does the square come out whole with the overcut? | Yes, whole |
| A small circle and a letter: are they clean? | Yes, both clean |

## 8. A sticker with a weeding frame

**Do** Import `samples/shapes-apart.svg` (a square with a hole, a circle, a triangle and a long
rectangle below them), choose **Knife** and switch the layer on. **Weeding frame** on, margin 5 mm, **Dividing lines** on. Prepare job, Start.
**Expect** The shapes are cut first (inner ones before outer ones), then a rectangle 5 mm around all
of them, then straight cuts through the gaps between the shapes. No dividing line cuts through a
shape. The waste comes off in pieces.

| Record | |
| --- | --- |
| The order: shapes, then the frame, then the lines | Yes. One dividing line only, the horizontal one between the top row and the long rectangle: as designed, a line runs across the whole frame, and every vertical one would cross the long rectangle |
| Does any line cut a shape? | No: the only line runs in the gap between the rows |
| Is the weeding easier with the lines? | Yes |

## 9. Stop and pause

**Do** With a pen, start a job with many lines: import `samples/letters.svg`, choose **Pen** and tick
"Fill the shapes with lines too". Press **Pause** in the middle, wait, **Resume**. Then press **Stop**.
**Expect** After Pause the plotter ends the move or two that it has and stands; Resume goes on where
it stopped, with no gap and no line twice. After Stop it ends what it has and lifts the pen. The job
says Stopped.

| Record | |
| --- | --- |
| How many moves the plotter still made after Pause, and after Stop | After Pause many moves, for about 4 s, not one or two: Rezik had sent well ahead of the plotter. The pace counts only the length of a move at the speed of the head, not the time to lift and lower the pen nor to speed up and slow down, which on the short lines of a fill is most of the time. Finding. After Stop about 5 s more, for the same reason |
| Does Resume go on cleanly? | Yes, with no gap and no line twice |
| Is the pen up after Stop? | Yes; the job says Stopped |

## 10. A line that breaks

**Do** Start the same long job and pull the USB adapter out of the computer.
**Expect** The panel says that the line to the machine broke, the job says Failed, Start is not
possible. After plugging in and Connect a new job runs.

**Do** Start it again and this time switch the plotter off (or pull the cable at the plotter).
**Expect** Rezik notices nothing and sends the job to its end. This is known and written in the guide.

| Record | |
| --- | --- |
| What the panel says after the adapter was pulled | The panel Machine of Rezik says that the line broke; the job Failed, Start not possible. After plugging in and Connect a job ran again |
| What happens when the plotter is switched off | Rezik notices nothing and sends the job to its end, as known and written in the guide |

## 11. A long job

**Do** With a pen and at least 600 mm of paper from the roll: Calibrate, **Test the feed**, length 500.
**Expect** The plotter draws a mark, **feeds the paper** by 500 mm and back three times, and draws a
mark at the start after each run. If instead the head runs across the paper, tick "The material is
fed along the y axis of the machine" in Settings and run it again.

**Do** Measure how far the last mark at the start is off the first, and the distance from the first
mark to the mark at the far end.

**Do** Set **Length of a panel** to 300 mm. Import `samples/long-1000.svg` (105 mm wide, 1 m long,
with shapes all along it) and draw or cut it.
**Expect** The plotter finishes the first 300 mm before it goes on, and never returns over the whole
length.

| Record | |
| --- | --- |
| Does the test feed the paper, or run the head across? The setting that is right | It feeds the paper: the feed is along x of the machine, the default (the box for y not ticked) |
| The last mark is off the first by (mm) | 0: the marks at the start lie on one another |
| The fed length, measured (it should be 500 mm) | 500 mm |
| The long job: done panel by panel? Do the ends of the shapes meet? | Yes, panel by panel (300 mm), with no return over the whole length; the shapes meet |

## 12. The pace (on scrap, with a pen)

The memory of the plotter is not known. This part finds how much room there is.

**Do** Type a speed of the head in Settings that is twice the one on the panel. Draw the filled shape.
**Expect** Not known. Either the plotter keeps up for a while and then draws garbage, or it copes.
Set the right speed again afterwards.

| Record | |
| --- | --- |
| What the plotter does at twice the speed | It copes: `letters.svg` filled, at 200 typed and 100 on the panel, drawn with no garbage (fill lines 0.5 mm apart). The plotter drew for about 17 s more after Rezik said Finished, so its memory holds at least that much of such a job |
| At the right speed: does a job of several minutes run clean to its end? | Yes, clean to its end |

## 13. The guide, read as a stranger

**Do** Read the part "A plotter" of `docs/guide.md` and do what it says where you have not.

| Record | |
| --- | --- |
| What is wrong, missing or hard to follow | Nothing: clear, nothing missing |

## 14. The fixes after parts 7 and 9

The pace now counts the time to lift or lower the tool. A test of the play of the axes was also
added, and taken out again after this part showed no play. Use the new packages.

**Do** In Settings of the plotter, **Time to lift or lower the tool** shows 80. With a pen, draw
`samples/letters.svg` filled with lines 0.5 mm apart, at the right speed of the head (100). Press
**Pause** in the middle, and later watch the end of the job.
**Expect** After Pause the plotter stops within about a second. When Rezik says Finished, the plotter
is done or nearly. If it still draws for seconds, raise the time (try 100 to 150); if it stands still
between the lines, lower it.

**Do** With the knife on foil, offset 0.25 mm, cut a square of 10 mm again.
**Expect** All four corners sharp.

| Record | |
| --- | --- |
| After Pause, and after Finished: how long the plotter still draws | After Pause about 1 s (before the fix 4 s); after Finished about 1 s; no stops between the lines |
| The time of the tool that is right | 80 ms, as it comes |
| The test of the play (pairs of lines with a pen, since taken out) | Pair 1 in both, the long lines: no play that the pen shows on either axis. The step grows from pair 2 on and is plain at pair 11 (0.5 mm), so the test shows play: the axes have none above about 0.025 mm. Play 0 saved. The text of the guide was not clear at first (what to count) |
| The square of the knife: its four corners | All four sharp, at offset 0.25 mm and play 0. The toolpath is the same as in part 7, so only the pace changed: with the time of the tool Rezik no longer runs seconds ahead, and the plotter no longer holds many commands. Likely the plotter smooths the moves that wait in its memory, which rounded the small arcs that turn the blade; not proven |

## 15. The release

- [x] "not released yet" in `CHANGELOG.md` replaced by the date
- [x] The tag `v0.2.0` pushed; the workflow makes the draft release (run 50777371909)
- [x] The packages of the draft compared with `SHA256SUMS.txt`: all five match
- [x] The draft published, 2026-12-21

## 16. Finish

- Findings to fix before the release, and the ones for the next milestone: fixed before the release, by the maintainer's choice: the pace counted no time for the tool, so Pause and Stop came 4 to 5 s late (part 9), and with that the plotter cut two corners of a square round (part 7). Play of an axis was suspected for the corners; a test of it showed none, and it was taken out at the maintainer's choice. Both checked again in part 14. For the next milestone: none
- Signed (date, name): 2026-12-21, gashpie
