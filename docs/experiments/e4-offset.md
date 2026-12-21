# E4: The offset of a tool path and a pocket

Status: done on 2026-12-21. cavalier_contours is good enough for the paths of a mill: its offsets
are exact, arcs stay arcs, islands and places where the tool does not fit come out right, and it is
fast. It is the library of milestone 7, waiting for the maintainer's yes to the dependency.

## Questions

- Is the path of a tool that goes around a shape (outside or inside) the radius of the tool away
  from the shape everywhere, also at concave and convex corners and along arcs?
- Does a pocket made of rings, each a step further from the wall, leave no material where the tool
  fits, keep away from islands, and stay out of a gap narrower than the tool?
- Is it fast enough for a sheet of 1,000 parts?

Whether the library builds for WebAssembly was answered by E2 (`e2-wasm.md`): it does, with no
imports and the same numbers.

## What was tested

`experiments/e4-offset/` is a crate of its own (nothing in it reaches the core) with
cavalier_contours 0.9.0. Run it with `cargo run --release` in that folder. The tool has a diameter
of 3.175 mm (1/8 inch) and a pocket steps 40 % of it. The raw output is in `e4-offset-run.txt`.

- **A.** A concave star with 7 points, offset outside and inside, and a rectangle with round
  corners, offset inside. Every vertex and the middle of every segment of the path is measured
  against the shape.
- **B.** A pocket of a 60 × 40 mm rectangle with an island (a circle of 8 mm) and a notch 2.5 mm
  wide, narrower than the tool. Rings are the offsets of the shape at the radius, the radius plus a
  step, and so on, each from the shape and not from the last ring, until nothing is left. Then every
  point of a 0.1 mm grid that the tool can reach whole (inside, outside the holes, at least the
  radius from every wall) is measured to the nearest ring, and every ring to the nearest wall.
- **C.** 1,000 stars with a hole: the outline of each, then the pocket of each.

## Results

| Test | Result |
| --- | --- |
| A, star outside | one path, the worst error 4e-15 mm; convex corners get an arc of the radius |
| A, star inside | one path, the worst error 4e-15 mm |
| A, rounded rectangle inside | one path, its 4 arcs stay arcs, the worst error 2e-15 mm |
| B, gouging | no ring comes closer to a wall than the radius (by 3e-15 mm) |
| B, coverage | 22 rings, 98 segments; of 168,304 points the furthest is 1.03 mm from a ring, less than the radius 1.59 mm, so nothing is left |
| B, the narrow notch | no ring enters it (the gouging check covers it) |
| C, 1,000 parts | outlines 5 ms, pockets 50 ms (11,000 rings) |

Measured on an Intel Xeon E5-2673 v4, release build, one thread.

## Conclusions

- **cavalier_contours does the offsets of milestone 7**: outlines outside and inside, and pockets
  as rings of `Shape::parallel_offset`, each from the shape. A ring from the shape and not from the
  last ring keeps the error from adding up.
- **Arcs stay arcs.** An arc of the path can be written as `G2`/`G3`, or flattened in `cam` with the
  tolerance that the rest of the toolpath has. The first is shorter G-code; which one is decided in P4
  and P5.
- **What the tool cannot reach is left**, as it must be: the material in a concave corner and in a
  gap narrower than the tool. A warning for it (P7) compares the pocket with what the rings cover.
- **Rings are not yet one path.** Linking them (from the middle out, with a move that stays inside
  the cut material) is the work of P4.
- **i_overlay is not needed for this.** It stays the library for booleans of shapes (a union of
  overlapping parts before a pocket), if that is wanted later.

## The dependency

`cavalier_contours` 0.9.0, licence MIT OR Apache-2.0, in `cam` (or `geom`). What it brings:
`ahash`, `cfg-if`, `num-traits`, `once_cell`, `smallvec`, `static_aabb2d_index` (all MIT OR
Apache-2.0) and `zerocopy` (BSD-2-Clause OR Apache-2.0 OR MIT). No GPL, nothing in C.
