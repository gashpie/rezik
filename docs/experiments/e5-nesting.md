# E5: Nesting of real drawings with sparrow

Status: done on 2026-12-22. sparrow is good enough for milestone 9, when our code simplifies the
outlines first. The maintainer agreed to the dependencies on 2026-12-22.

## Questions

- How good is a layout of 10, 50 and 200 parts, and how does it depend on the time and the threads?
- Is the gap kept?
- What does it do with tiny, thin, rough and almost identical shapes?
- Can it be cancelled?
- What does it bring with it, and under which licences?

## What was tested

`experiments/e5-nesting/` is a crate of its own (nothing in it reaches the core) with sparrow at the
commit `07f8bf53dc4d517f2b7c18a07047365e80a2c0d9` and jagua-rs 2.0.0. Run it with
`cargo run --release` in that folder. The parts are discs, stars, gears, plates, brackets and U shapes of 10
to 70 mm on a material 300 mm wide. Every layout is measured by code that shares nothing with the
solver: all the parts there, the least gap between two parts, the distance from the edge. The raw output is
in `e5-nesting-run.txt`.

## Results

| Parts | 3 s | 10 s | 30 s |
| --- | --- | --- | --- |
| 10 | 66.2 mm, ends by itself | the same | the same |
| 50 | 261 mm, 65.7 % used | 247 mm, 69.3 % | 244 mm, 70.4 % |
| 200 | 1117 mm, 63.5 % used | 1079 mm, 65.7 % | 1036 mm, 68.4 % |

- **The gap is kept to about 0.002 mm** when the solver is given exactly the gap that is wanted: some layouts had
  1.998 mm for 2 mm. With the correction below, every layout has at least what was asked for.
- **More threads help little:** 1, 3 and 8 threads differ by 3 % at most in 10 s, less than another time does. The
  number is one run of each, so small differences mean nothing.
- **The time to read a shape grows with its points** and is the slow part: 0.1 s for a disc of 72 points,
  1.3 s for one of 500. A shape of 5,000 points was not read in 23 s, and as the shapes are read by
  threads that the whole process shares, it held up the other jobs too.
- **Reading cannot be cancelled.** The solver itself stops within 0.1 s for 200 parts and within 2 s for 1,000.
  On 4 cores 200 different parts are read in 2.4 s and 1,000 in 12 s.
- **Odd shapes:** tiny parts, slivers, repeated points, shapes far from the origin and a hundred of the same part all work. A
  shape without area, one that crosses itself, a part wider than the material and an empty job come back as an
  error, not as a crash.

## Conclusions

- **sparrow does the nesting of milestone 9**, 10 s is a good first value, and 3 threads are enough.
- **Our code simplifies each outline before it is given to the solver**: within 0.05 mm, and more loosely when it
  still has over 200 points. The gap grows by twice that error and by 0.01 mm, so the real parts keep it. With this the
  shape of 5,000 points is read in half a second.
- **A shape without area** (an open line is a part too) is given as a narrow rectangle around it.
- **A part that repeats is given once with a number of pieces**, so its shape is read once.
- **Cancel in the application does not wait for the solver.** Its result is thrown away when it comes, and the solver is told to stop.
- **The check of each layout by our own code stays.** It cost nothing here and found the missing 0.002 mm.
- **An outline that crosses itself** can still be refused. One such part refuses the whole job, so P4 has to say
  which part it is.

## Dependencies

- `sparrow`: MIT, from its git repository at the commit above (the crate of that name on crates.io is something else).
- `jagua-rs` 2.0.0: MPL-2.0, from crates.io, used unchanged. It does not affect the licence of our code. The packages
  have to say where its source is, which `THIRD-PARTY-LICENSES.txt` can do.
- With them come about 35 crates that the application does not have yet (geo, i_overlay, rayon, rand and
  others), all MIT, Apache-2.0 or Zlib. None is GPL.
- They build with stable Rust. The nightly compiler is needed only for a feature that is not used.

## Not tested

Drawings of the maintainer, and a computer slower than this one (Intel Xeon E5-2673 v4, 40 threads; the test on 4 cores
used the same processor).
