# Milestone 11: the maintainer's check

The new functions on the real machines, and what waits since 0.6.0. Write what you saw into the tables. A hand stays near the
switch of the machine all the time. Use scrap.

## The mill: why a pocket is too deep

In milestone 7 a pocket of 1.5 mm came out 1.82 mm deep, and another program cuts too deep on this mill too. The program that Rezik sends is exact (it is
tried on a model of the material and on a simulator of GRBL), so it is something on the mill, and one test piece tells what.

**Do** Open `docs/acceptance/samples/mill-depths.rezik`, with a flat tool of 3 mm or 1/8" as the tool 1, in a flat piece of plywood of
at least 70 × 40 × 6 mm that is clamped or glued down over its whole area. Mark the tool with a pen where it goes into the collet. Set the zero of Z with paper and write down how thick
the paper is. After the job, before you move anything, let the tool come down onto the top of the piece again with the same paper and write down the Z that the
window shows. Measure the depths with the depth rod of a calliper, in the middle of each pocket.

| Asked | 0.5 | 1 | 1.5 | 3 |
| --- | --- | --- | --- | --- |
| In one pass (the lower row) | | | | |
| In passes of 0.25 mm (the upper row) | | | | |

| Record | |
| --- | --- |
| The thickness of the paper | |
| Z on the top of the piece after the job (0 is right) | |
| The mark on the tool: did it come out of the collet | |

What it means:

| What was measured | What it is | What helps |
| --- | --- | --- |
| Every pocket too deep by the same, and Z after the job is 0 | The zero: the paper is pressed, or the piece lies lower when the tool pushes it than under the paper | Set the zero of Z so much higher; clamp the piece in the middle too |
| Every pocket too deep by the same, and Z after the job is more than 0 | The tool was pulled out of the collet, or the spindle slipped in its holder, at the beginning | Clean and tighten the collet, use the right one for the shank |
| The error grows with the depth, the same in both rows | The scale of Z (`$102`), or the calliper | Jog Z by 20 mm and measure; correct `$102` by the ratio |
| The upper row (12 passes for 3 mm) is worse than the lower one | Steps are lost on the way up: the spindle is too heavy for the speed of Z | Lower `$112` and `$122` of the mill |
| The lower row is worse than the upper one | The cut pulls the tool or bends the frame: too deep for one pass | Shallower passes; a slower feed |
| Only the pockets cut last (at the right and above) are too deep | The tool comes out little by little | As for the collet |
| Every depth is right | The pocket of milestone 7 had another cause (the wide layer of dust, the paper) | Nothing |

Rezik adds no correction of its own: it would hide the cause, and it would be wrong with the next tool.
