# Milestone 10: the maintainer's check

The new window on the real machines. Write what you saw into the tables. A hand stays near the switch of the
machine all the time. Use scrap. The protocol did not change, so a server of 0.5.0 is enough; install the
application 0.6.0 on every computer that you draw on.

## 1. The window

**Do** Open the application on each computer, and open one of your projects.
**Expect** The machines, their settings and materials are there. Nothing is cut off or too small to read.

| Record | |
| --- | --- |
| The computer of the laser and the plotter | 2026-12-23: 0.6.0 opened, both machines are there |
| The computer of the mill | 2026-12-23: 0.6.0 opened, the mill connects and its tools are there |

## 2. The laser

**Do** Connect, set the origin, prepare a short job, run **Outline**, start it. Pause it, resume it, then run it
again and press **Stop** in the bar at the bottom.
**Expect** The big button is always the next step. Before the start the window asks. Pause and Stop work at once.

| Record | |
| --- | --- |
| The job from connecting to its end | 2026-12-23: ran to its end, with a pause and a resume in the middle |
| Pause, Resume, Stop | 2026-12-23: all three work; Stop stopped the head at once and the laser went dark |

## 3. The plotter

**Do** Set the origin on its panel, tick the steps in the window, and draw or cut a short job.
**Expect** The window does not offer what a plotter cannot do (the arrows, the zero of Z).

| Record | |
| --- | --- |
| The job | 2026-12-23: ran correctly |

## 4. The mill, with a change of the tool

**Do** A job with two tools: set the origin and the zero of Z with paper, **Outline**, start. At the change put in the
other tool, set the zero of Z again and press **Continue**.
**Expect** The window names the tool to put in, and does not let you continue before the new zero of Z.

| Record | |
| --- | --- |
| The job and the change of the tool | 2026-12-23: ran to its end; the window named the tool to put in and asked for the new zero of Z |

## 5. The cable and another computer

**Do** Pull the USB cable of a machine out while it runs a harmless job. Then run a job from another computer.
**Expect** The window says that the machine is lost and what to do. From another computer it warns before the start.

| Record | |
| --- | --- |
| The pulled cable | 2026-12-23: the window said that the machine is lost and what to do |
| The job from another computer | 2026-12-23: it warned before the start, and the job ran to its end |

## 6. The calibration

**Do** Open **Settings**, **Calibrate** on one machine, and go through it to the end.
**Expect** The arrows, the origin and Stop are at hand without closing it.

| Record | |
| --- | --- |
| Which machine, and how it went | 2026-12-23: the plotter, gone through to the end |

## Sign-off

| | |
| --- | --- |
| Everything passed, or the tasks made of what did not | Everything passed |
| Signed | 2026-12-23, gashpie |
