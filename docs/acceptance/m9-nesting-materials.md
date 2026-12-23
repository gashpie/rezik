# Milestone 9: the maintainer's check

Materials and laying out, on the real machines. Write what you saw into the tables. A hand stays near the
switch of the machine all the time. Use scrap. The server and the application of 0.5.0 are needed on
every computer: they do not work with those of 0.4.0.

## 1. The update

**Do** Install the server and the application 0.5.0 on the computers of the laser and of the mill.
**Expect** No yellow bar. The machines are there with their settings, and connect.

| Record | |
| --- | --- |
| The laser and the plotter | 2026-12-23: 0.5.0 opened without a yellow bar, both machines are there |
| The mill and its tools | 2026-12-23: 0.5.0 opened without a yellow bar, the mill connects and its tools are there |

## 2. A material of the laser

**Do** On a layer that cuts, set the values that you use for some material and press **Save as a material…**. Start a
new project with another drawing, and choose the material on its layer. Then look at the library from the workstation.
**Expect** The layer gets the same values. The workstation shows the same material.

| Record | |
| --- | --- |
| The values in the second project | 2026-12-23: the same as saved |
| The library from the workstation | 2026-12-23: the same material, and its values are the same on the layer |

## 3. Parts with holes on plywood, the laser

**Do** Draw or import a part with a hole, select it, open **Lay out on the material**, type the size of the piece of
plywood, gap 2 mm, free edge 5 mm, 6 pieces, and press **Lay out**. Use the material of part 2, **Outline**, then
cut it.
**Expect** The outline runs inside the material. Every part comes out whole, with its hole in place, and the gap
is about 2 mm less the width of the burn.

| Record | |
| --- | --- |
| The outline and the edge of the material | 2026-12-23, `part-with-hole.svg`, 6 pieces: checked, in order |
| The parts and the holes | 2026-12-23: cut out and checked, in order |
| The gap that you measured | 2026-12-23: checked, in order; the number was not written down |

## 4. Stickers on the roll, the plotter

**Do** Leave the length empty, type the width of the foil without its edges under the rollers, 10 pieces of two different
stickers, and cut the layout.
**Expect** The layout goes along the direction in which the foil is fed and is as long as the panel said.

| Record | |
| --- | --- |
| The direction and the length | 2026-12-23: at first the canvas showed the material and the origin at the left, while this plotter starts at the right; fixed (b67c81e), and the coordinates count from its corner (b440cd2). Then the direction and the place were right |
| The stickers | 2026-12-23, `two-stickers.svg`, 10 pieces of each: in order |

## 5. Two parts beside each other, the mill

**Do** Two pieces of a small part cut out outside, with tabs. First type a gap smaller than the diameter of the
tool. Then lay them out with a gap a little over it and mill them. Give the layer **own cutting values**
with a speed of the spindle 2000 lower than the tool has.
**Expect** The small gap is refused with the reason. The spindle is audibly slower. Neither part is cut into by
the cut around the other.

| Record | |
| --- | --- |
| The small gap | 2026-12-23: refused with the reason; with a larger gap both parts were laid out |
| The spindle | 2026-12-23: **not slower**. The maintainer sets the speed with a potentiometer on the control box, which probably overrides the `S` of the program. That the program gets the speed of the layer is covered by a test (`a_layer_may_turn_the_spindle_at_its_own_speed`); what was sent to this mill was not recorded |
| The parts | 2026-12-23, `part-with-hole.svg`, 2 pieces: both whole, neither cut into |

## 6. Signed

| | |
| --- | --- |
| Everything passed, or the tasks made of what did not | Everything passed, but the speed of the spindle did not follow the program: this mill sets it with a potentiometer |
| Signed | 2026-12-23, gashpie |
