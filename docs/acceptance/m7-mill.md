# Milestone 7 acceptance: the mill

Done by the maintainer on the real mill (Two Trees TTC450 Ultra) and, shortly, on the laser and the
plotter. Nothing in this list was ever tried on a real mill: the application was built against the
fake GRBL device and grbl-sim, from what the machine said of itself (`docs/machines/mill.md`). Fill in
every `___`. The milestone is done when every part passes or its record is turned into a task, and
Rezik 0.3.0 is released.

| | |
| --- | --- |
| Date | 2026-12-21 (sections 2 and 4 to 11), 2026-12-22 (section 3) |
| Packages (the run of `release.yml`) | AppImage of runs 50794349084, 50844557043, 50850066814, 50854702877, 50868123884, 50882926104 and 50987387422, each after a fix found here |
| Material, tools and spoilboard used | Plywood; tool 1 a flat cutter of 1 mm, tool 2 a V cutter of 20°, both at S1000 |

## 1. Rules of safety

Those of [the guide](../guide.md#safety). For this check also:

- **Never home the mill.** Homing stays off; if a `$H` is ever sent, switch the mill off.
- **Keep a hand near the switch of the mill** during the first moves of every part of this list. Stop
  in the application is a soft stop over USB, not an emergency stop.
- Before the first job in material, run it in the air: set the zero of Z 20 mm above the material.
- Eye protection, and a vacuum at the tool.

## 2. The package and the old configuration

**Do** On the computer at the machines start `Rezik_0.3.0_amd64.AppImage` (or the archive).
**Expect** The window opens. **About** says "Rezik 0.3.0". The list of machines has the laser and the
plotter, with their settings of before.

| Record | |
| --- | --- |
| What About says | "Rezik 0.3.0" |
| The machines in the list, and their settings | The computer at the mill had no Rezik before: only the default laser. Section 3 is done on the other computer. |

## 3. The laser and the plotter, as before

**Do** Connect the laser, Unlock, set the origin, import `samples/rectangle-100x50.svg`, Prepare job,
Outline, Start at a low power on scrap. Disconnect. Then the plotter with a pen on paper: the same
drawing, switched on for the plotter, Start. Disconnect.
**Expect** Both as in milestone 6: the rectangle the right way up, 100 × 50 mm. A project of 0.2.0
opens.

| Record | |
| --- | --- |
| The laser cuts as before | Yes: the rectangle above the origin, the outline from the origin to the right and up, 100 × 50 mm the right way. First the AppImage did not start at all: `rezik.toml` had `play_x` and `play_y`, written by a development build, and a key that was not known stopped the application with the message only on stderr. Fixed: such a key is ignored, any other mistake starts with the default settings and is shown in the window, and a server that does not start leaves the window open and says why |
| The plotter draws as before | Yes, 100 × 50 mm, the same commands as 0.2.0 with the same profile (checked). A calibration on the way, done by mistake, switched off Invert x; ticked again, the drawing is as before |
| A project of 0.2.0 opens | Yes, with all its drawings and layers |

## 4. The mill is set up

**Do** Settings, **Add: Mill (GRBL)**. Choose its port. Check **Highest speed of the spindle (S)**:
10000. Homing is not ticked. In **Tools**, the first one is a flat cutter of 3.175 mm: set it to the
cutter that you have in the collet. Add tool 2 for engraving (a V bit with its angle, or a small flat
cutter). Type the thickness of the plate of the probe, measured. Save.
**Expect** `rezik.toml` has a third `[[machines]]` with `kind = "grbl-mill"`, `homing = false` and the
two tools.

| Record | |
| --- | --- |
| The tools as typed | 1: flat 1 mm; 2: V 20°. Spindle S 1000 for both (10000 was typed first; the maintainer runs S1000 in Kiri:Moto) |
| `rezik.toml` | `kind = "grbl-mill"`, `homing = false`, the two tools, port by `/dev/serial/by-id`; the maintainer set `invert_y = true` |

**Do** Switch the mill on and press **Connect**.
**Expect** The mill says it is in an alarm (it starts so). **Unlock** ends it. Nothing moves. No
**Home** button.

| Record | |
| --- | --- |
| The alarm after connecting, and Unlock | **No alarm**: the mill starts idle although `$22=1`. At the first connection after Universal G-code Sender the jog was disabled until Stop (a state left by the other program, probably Hold; task: say why the jog is disabled). |
| Nothing moved | Yes |

## 5. Jogging

**Do** With the tool high above the table, jog X and Y by 10 mm both ways, and **Z ▲** and **Z ▼** by
1 mm.
**Expect** The arrows move the tool the way they show, as far as the step says. **Z ▲** lifts the tool.

| Record | |
| --- | --- |
| X and Y the way of the arrows | Yes |
| Z ▲ lifts, Z ▼ lowers, by the step | Yes |

## 6. The zero of Z by paper

**Do** Clamp a piece of scrap. Move the tool over it, then down with small steps (0.1 mm near the
material) until it drags a sheet of paper. **Set Z zero**. Then **Z ▲** by 10 mm.
**Expect** The panel shows the zero of Z as set; Z of the work position is 0 at the paper, then 10.

| Record | |
| --- | --- |
| Z after the zero, and 10 mm up | 0.0, then 10.0, after two fixes: the mill reports four axes (`MPos:x,y,z,a`, fixed in `dc3bb8c`), and the work zero is read from `$#` (`5478690`) |

## 7. The probe

**Do** Without any motion: clip the wire to the tool, then touch the plate to the tool by hand, and
take it away.
**Expect** Next to **Probe Z** the panel says "The probe touches." while they touch, and "The probe
does not touch." when they do not. If it never changes, stop here: the machine does not feel the
plate, and a probe would push the tool into it.

| Record | |
| --- | --- |
| The panel follows the touch | No. The mill reports no `Pn:` at all, even at a touch |

Then in the air: lift the tool 30 mm above the plate, clip the wire to the tool, and touch the plate
to the tool by hand while it goes down.

**Do** **Probe Z**, and lift the plate against the tool before it goes 25 mm.
**Expect** The tool stops at the touch. The zero of Z is set the thickness of the plate below where it
touched.

| Record | |
| --- | --- |
| The tool stops at the touch | **No: the tool went on and the 1 mm cutter broke.** (Done before the check without motion was in this list; it was added in `49e1bde`.) |
| Z of the work position after it (should be the thickness of the plate) | Not set: the maintainer pressed Stop |

**Do** Lay the plate on the material under the tool, 5 to 10 mm below it, and **Probe Z**. Then take
the plate away and jog down to the material with paper.
**Expect** The tool stops on the plate; the zero is on the material. By paper the tool is at Z 0
within 0.1 mm.

| Record | |
| --- | --- |
| Z by paper after the probe | Not done |

**Do** Lift the tool 30 mm above anything, clip the wire, and **Probe Z** with no plate under it.
**Expect** The tool goes down 25 mm and stops in alarm 5, "the probe touched nothing". The zero of Z
is not set. **Unlock** ends it.

| Record | |
| --- | --- |
| What the panel said | Alarm 5 after 25 mm, as expected (trace: `ALARM:5`, then `[PRB:...:0]` and `ok`) |

If the probe does not work at all, say so here, and do the rest by paper: **The probe does not work: a fault of the controller.** The plate and the wire measure right, and the mill does not feel the touch even in its own measurement from its panel (`[MSG:Focus start]`). The rest is done by paper.

## 8. The calibration guide

**Do** Clamp flat scrap. Set the origin and the zero of Z on it. **Calibrate**: tool 2, depth 0.2 mm,
size 100. Engrave the pattern, choose the picture that you see, measure the sides, save.
**Expect** The pattern is engraved shallow. After the calibration a second pattern comes out the right
way up and 100 × 50 mm.

| Record | |
| --- | --- |
| The picture chosen, and what was saved | ___ |
| The second pattern: the way up, the sides in mm | ___ |

## 9. A part with a change of the tool

Material: plywood or MDF 3 mm thick on a spoilboard, clamped. Tool 2 in the collet.

**Do** Import `samples/mill-part.svg`. In the panel **Layers**, for the mill:

| Layer | Operation | Tool | Depth mm | Tabs |
| --- | --- | --- | --- | --- |
| engrave | Engrave | 2 | 0.3 | |
| pocket | Pocket | 1 | 1.5 | |
| holes | Drill | 1 | 3 | |
| outline | Cut out (outside) | 1 | 3 | 2 |

Thickness 3, safe height 5. Switch on all four, **Prepare job**.
**Expect** The cuts are drawn: the zigzag light, the pocket darker, the outline darkest, no red. A
time of a few minutes. No warning.

| Record | |
| --- | --- |
| The preview, the time, warnings | Right, no warning. 20 minutes: tool 1 is a flat cutter of 1 mm at 80 mm/min, not 3.175 mm |

**Do** Set the origin at the corner of the material, the zero of Z with tool 2, **Outline**.
**Expect** The tool rises to 5 mm and runs a rectangle around the part (3.4 to 66.6 mm by 3.4 to
46.6 mm from the origin: the drawing and the radius of tool 1 around it) with the spindle off.

| Record | |
| --- | --- |
| The outline: height, spindle, where | At the safe height, spindle off, around the part. (Origin at the bottom left since `7358a0d`) |

**Do** **Start**.
**Expect** The spindle starts, waits about 3 s, and the zigzag is engraved. Then the tool rises, the
spindle stops, and the panel says to put in tool 1 (part 2 of 2). **Continue** is not possible yet.

| Record | |
| --- | --- |
| The engraving and the stop for the change | Yes. Task: the panel did not say which tool the job starts with (done: it says so since this commit) |

**Do** Change to tool 1, set the zero of Z again (paper or probe), **Continue**.
**Expect** The pocket, the two holes and the outline in passes of 1 mm; the outline leaves two tabs.
The job ends with the tool up and the spindle off.

| Record | |
| --- | --- |
| The job to its end | Yes, with two tabs. Task: each part starts the spindle (`M3`) before it lifts the tool to the safe height (done: up first since this commit) |
| The part: outside 60 × 40 mm (calipers) | 59.69 × 39.82 |
| The pocket: 20 × 10 mm, 1.5 mm deep | 19.52 × 9.52, **1.82 deep**. The toolpath in the trace is exact (the centre of the tool from 20.5 to 39.5 and 17.5 to 26.5). Z travels right (30 mm jogged, 30.1 measured); Kiri:Moto with UGS cuts too deep on this mill as well. Cause not known yet |
| The holes: 44 mm apart, through | 43.67, not measurable exactly |
| The tabs: two, holding | Yes |
| The engraving: as deep as the paper zero left it | Yes |

## 10. Stop

**Do** Start the part again in fresh material, and press **Stop** in the middle of the pocket.
**Expect** The mill stops within a moment, and the spindle stops. The job is stopped. After it the
mill may need **Unlock**; set the origin and the zero of Z again.

| Record | |
| --- | --- |
| How fast it stopped, the spindle | At once, the spindle too |

**Do** Start again and press **Stop** while the job waits for the change of the tool.
**Expect** The job is stopped; nothing moves.

| Record | |
| --- | --- |
| Stop during the change | Stopped, nothing moved |

## 11. A pulled cable

**Do** With the tool in the air (zero of Z 20 mm above the material), start the part and pull the USB
cable during the pocket. **Keep a hand on the switch of the mill.**
**Expect** The panel says that the line to the machine broke, and the job failed. The mill finishes
the moves that it has got, a few at most, **and its spindle may keep turning**: switch it off. Plug
in, connect, Unlock.

| Record | |
| --- | --- |
| What the panel said | The line to the machine broke |
| What the mill did, how long | Stopped; the spindle stopped on its own after a moment |

## 12. Signed

| | |
| --- | --- |
| Everything passed, or the tasks made of what did not | Everything passed but the probe. Tasks for later: (1) the probe, when the controller of the mill sees its input again (its own panel does not see it either, the probe itself measures right); (2) a pocket cut deeper than asked (1.82 mm), also with Kiri:Moto and UGS, while the toolpath is exact and the Z axis measures right; (3) say why jogging is not offered when another program left the machine in Hold |
| Signed | 2026-12-22, gashpie |
