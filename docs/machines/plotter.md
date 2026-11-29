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
- The scale that makes the cut the right size is **0.978593** on both axes (found by the maintainer
  with Plotcut). In Rezik the calibration guide finds it again; this number is what to expect.

## The pace

The plotter has no flow control, so the program must not send faster than the machine cuts. Plotcut
waited after every command for the length of that move divided by the speed, and sent the next one
only then. With **4 inches per second** (101.6 mm/s), which is the speed set on the panel, a job of
32 m of path ran for 5 min 38 s and ended well (2026-11-12).

From the log: the first move of a job, 12,855 units (321 mm) with the knife up, was followed by a wait
of 3.15 s; six cuts of 577 to 631 units were 139 to 152 ms apart. Both are 102 to 104 mm/s.

Not known: how large the memory of the plotter is, what it does when the memory overflows, and
whether it would answer a question of HPGL (`OI;`, `OE;`). Rezik does not depend on any of them.

## What the maintainer does on the panel

Sets the origin, moves the head, sets the speed and the force of the knife. The application cannot
do or read any of these.
