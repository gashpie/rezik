# Plotter

**SeikiTech SK-870T**, a cutting plotter with a drag knife, fed from a roll.

Nothing here was captured for Rezik on the machine. The facts come from the maintainer's earlier
program for this plotter, Plotcut: from its saved configuration of the device and from its log of the
bytes that it wrote to the port (read on 2026-11-29). Plotcut is GPL-3.0-only, so only these facts are
used, and none of its code.

## The line

| | |
| --- | --- |
| Port | a USB serial adapter (`/dev/ttyUSB0` on the maintainer's computer) |
| Speed and frame | 9600 baud, 8 data bits, no parity, 1 stop bit |
| Flow control | none: no XON/XOFF, no RTS/CTS, no DSR/DTR |
| Answers | none were ever read; the plotter is only written to |

## The language

HPGL, and of it only three commands were ever sent:

- `IN;` once, when a job starts,
- `PU x,y;` to move with the knife up,
- `PD x,y;` to move with the knife down.

The coordinates are whole numbers and absolute, counted from the origin that is set on the panel of
the plotter. One command is one move; a list of points in one command was not used. Speed and force
were not sent: they are set on the panel. No command ends a job.

The start of a real job (2026-10-29), as it went over the line, is the test sample
`crates/machine/tests/data/sk870t-start.hpgl`.

## Units, axes and scale

- The log fits **40 units to a millimetre** (the unit of HPGL, 0.025 mm): moves of about 600 units took
  about 145 ms at the speed below.
- The axes are **swapped**: x of the drawing is sent as y of the plotter. Nothing is mirrored.
- The scale that makes the cut the right size was **0.978593** on both axes in Plotcut. The
  calibration guide of Rezik found **0.9827** with a pattern of 400 mm, which then measured 400 ×
  200 mm (2026-12-21), so Plotcut's number was 0.4 % off. With the orientation of Rezik (y of the
  drawing down) the plotter needs the axes swapped and both inverted.

## The pace

The plotter has no flow control, so the program must not send faster than the machine cuts. Plotcut
waited after every command for the length of that move divided by the speed, and sent the next one
only then. With **4 inches per second** (101.6 mm/s), which is the speed set on the panel, a job of
32 m of path ran for 5 min 38 s and ended well (2026-11-12).

From the log: the first move of a job, 12,855 units (321 mm) with the knife up, was followed by a wait
of 3.15 s; six cuts of 577 to 631 units were 139 to 152 ms apart. Both are 102 to 104 mm/s.

What the check of 2026-12-21 showed with Rezik:

- The pace of the length alone is too fast for many short lines: lifting and lowering the tool, and
  the stop and the start around it, take time too. A fill of `letters.svg` (273 moves, 569 mm, 167
  changes of the pen) at a typed speed of 200 against 100 on the panel was sent in 2.8 s and drawn
  for about 17 s more. Its moves take 5.7 s at the speed, so about 14 s, some **85 ms a change of the
  pen**, is the tool. Rezik counts 80 ms (`tool_time`).
- The memory held that whole job, about 3.3 kB, with no garbage. How large it is, and what the
  plotter does when it overflows, is still not known.
- The paper was fed 500 mm three times there and back with no slip that could be seen.
- Two opposite corners of a square cut with the knife stayed round at every offset of the blade from
  0.25 to 0.35 mm while Rezik ran seconds ahead. With the time of the tool counted the same job came
  out with four sharp corners. The plotter likely smooths the moves that wait in its memory.
- A test of pairs of lines drawn with a pen from both sides showed no play in either axis, none
  above about 0.025 mm.

Not known either: whether it would answer a question of HPGL (`OI;`, `OE;`). Rezik does not depend
on it.

## What the maintainer does on the panel

Sets the origin, moves the head, sets the speed and the force of the knife. The application cannot
do or read any of these.
