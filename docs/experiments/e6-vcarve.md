# E6: Carving with a V bit

Status: done on 2026-12-25. Our own code reaches what milestone 11 asked for, so carving is a part of Rezik. No dependency was added, and nothing was
taken from another program.

## Question

Can the way of a V bit be made so that letters are within 0.1 mm of the drawn outline at the top, with sharp corners, and a page of
text within 5 s?

## The way of the bit

A V bit is as wide at the top of the material as it is deep. To touch both walls of a stroke, its tip has to go through the
middle of the largest circle that fits there, at a depth of the radius of the circle divided by the tangent of half of the angle of the bit.

The usual ways to find these middles are the medial axis of the shape (a Voronoi diagram of its pieces, which is hard to
make reliably) and offsets of the outline in many small steps (which leave steps in the corners). Neither is needed. For a point of the
outline the circle that touches the outline there from the inside is found directly: a circle in the direction of the normal that also touches another piece has a
radius given by one formula, another one gives it for the end of a piece, and the smallest of them is right. Three things make it work on real letters:

- The curves come as straight pieces up to 0.01 mm from the curve. A circle may cross a piece by as much; otherwise it would be tiny at every joint.
- A joint of a curve is touched at the joint, with the direction between the two pieces, and a piece in its middle.
- Where the middles of two neighbours are more than 0.25 mm apart, one is looked for between them.

Going round an outline the middles make one closed way. It goes through the middle of a stroke twice, once for each
wall. That costs time at the machine, but the second time cleans the groove and there are no lifts.

## Results

Measured by `crates/cam/tests/vcarve.rs`: a cone is led along the toolpath through a grid of heights of 0.05 mm, and every cell is
compared with how far it is from the outline as it is drawn. In mm:

| Shape, angle of the bit | left standing at the edge | cut over the edge | too high | too deep |
| --- | --- | --- | --- | --- |
| "Rež" 10 mm high, 60° | 0.000 | 0.011 | 0.054 | 0.044 |
| "gB8" 10 mm high, 60° | 0.000 | 0.014 | 0.044 | 0.038 |
| "Rež" 10 mm high, 90° | 0.000 | 0.011 | 0.031 | 0.025 |
| A star with 10 corners, 60° | 0.000 | 0.009 | 0.030 | 0.021 |
| A circle of 6 mm, 60° | 0.000 | 0.008 | 0.000 | 0.017 |
| A square of 10 mm with a floor at 1.5 mm, 60° | 0.000 | 0.000 | 0.160 | 0.017 |

The floor of a wide shape has ridges between the lines of the point; the lines are placed for 0.1 mm of them, and it is up to 0.2 mm where the last lines meet.

A page of 2,839 letters 4 mm high takes 0.7 s in a release build
(`cargo test --release -p cam --test vcarve -- --ignored --nocapture`).
