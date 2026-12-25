# Milestone 11: the maintainer's check

The new functions on the real machines, and what waits since 0.6.0. Write what you saw into the tables. A hand stays near the
switch of the machine all the time. Use scrap.

The most important things come first: 1 to 5 are worth doing before the release, the rest can be done when there is a use for it. **The protocol is
new, so the server and the application must both be 0.7.0 on every computer.** Copy your configuration before you install: an older version does
not open what this one saves.

## 1. The window, on every computer

**Do** Install both programs. Open the application, look at **Settings** and at the materials, and open one of your older projects.
**Expect** The machines, their settings and materials are there, each material with one row for its thickness. The machine connects on its own. The old
project looks as before.

| Record | |
| --- | --- |
| The laser and the plotter | |
| The mill | |

## 2. The laser

**Do** Choose a material of 3 mm with values that cut through. Open `samples/laser-parts.rezik`, set the origin and start. While it runs change the speed by the buttons to 90 % and back.
When the second part is being cut, press **Stop**, then **Go on**.
**Expect** Every cut begins in the waste and not on the line. The laser is dark over the tabs. After **Go on** the cut continues where it ended, with no gap and no part burnt twice for
longer than about a millimetre. The time that was said at the start is near to the one that it took.

| Record | |
| --- | --- |
| The time that was said, and the real one | |
| The place where it went on | |
| The small square in the hole: does it fit (the kerf in the project is 0.15 mm) | |

**Do** Select only the small square, tick **Only the selected objects** and choose **the corner of what is cut**. Set the origin on a leftover of the material, run the **Outline** and start.
**Expect** The cross on the drawing is in the corner of the square. Only the square is cut, with its bottom-left corner at the origin.

| Record | |
| --- | --- |
| The outline and the cut at the corner of the leftover | |

## 3. The mill: why a pocket is too deep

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

## 4. The mill: parts that fit together

**Do** Open `samples/mill-parts.rezik` with a flat tool of 3 mm or 1/8" as the tool 1, in plywood of 6 mm (or type its thickness), with a board under it.
**Expect** The tool goes down on a slope, not straight. There is a last thin pass along the walls. The corners of the hole have small round notches, and the small square fits into the hole.
Three tabs hold each part. In **Conventional** the tool goes so that it pushes itself away from the wall.

| Record | |
| --- | --- |
| Do they fit, and the size of the small square (20 mm is right) | |
| The walls after the last pass | |
| The time that was said, and the real one | |

**Do** Start it once more in the air (the zero of Z 20 mm higher), press **Stop** in the middle of the hole, move the tool away with the arrows and press **Go on**.
**Expect** The spindle starts, the tool goes over the place at the safe height and down, and the job continues.

| Record | |
| --- | --- |
| Go on after Stop | |

## 5. The plotter: cutting around a print

**Do** Open `samples/plotter-print.rezik`, switch on **Cut around a print** and save the sheet. Print it at 100 % and measure that the marks are 138 mm apart (along the longer side), or how much less. Put it in on purpose a
little crooked. Set the origin some 5 mm before the mark with the circle, find the four marks, and cut.
**Expect** The head goes to a place that it is sent to. The marks fit within 0.2 mm. The cut is the same distance (4 mm for the circle) from the picture all around.

| Record | |
| --- | --- |
| Does the head move by 0.1 mm when it is told to | |
| How well the marks fit, as the window says | |
| The distance of the cut from the circle, on four sides | |

## 6. More of the laser

| Do and expect | Record |
| --- | --- |
| **Test a material**: a grid of squares; a click on the best one saves its values | |
| The square for the kerf: type what you measured, and cut `laser-parts` again: the small square fits just so | |
| A layer that fills a letter **along the outline**: no lines are missing in the middle | |
| **Air during this layer**, if there is a valve or a relay on the output for the coolant | |
| The power changed while an engraving runs: it gets lighter or darker at once | |
| The cable pulled out while it cuts something harmless; connected again it offers to go on, and asks for the origin | |

## 7. More of the mill

| Do and expect | Record |
| --- | --- |
| Your name with **Text**, 20 mm high, **Carve with a V bit**, at most 3 mm: thin strokes shallow, wide ones deep, sharp corners. Write down the angle of the bit | |
| The speed of the job changed while it runs, also of the spindle if it follows the program | |
| Tabs moved by hand on the drawing are where they were put | |
| A job with two tools stopped after the change of the tool goes on with the second one | |

## 8. More of the plotter

| Do and expect | Record |
| --- | --- |
| A long job: the ring on the drawing is about where the head is, and the time that is left is about right | |
| **The plotter takes its speed from the program** in the settings: is the speed really the typed one, or the one on the panel | |
| Does something open the port reset the plotter (it moves or beeps when Rezik connects) | |
| A job stopped in the middle: choose the place on the drawing and go on | |

## 9. Drawings and texts

| Do and expect | Record |
| --- | --- |
| A DXF file from a program that you use opens in the right size | |
| A text with diacritics in your fonts, changed by a double click after the project was saved and opened | |
| The application ended by force while a drawing is not saved offers it at the next start | |

## Sign-off

| | |
| --- | --- |
| Everything passed, or the tasks made of what did not | |
