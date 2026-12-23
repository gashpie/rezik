# E3: Streaming to GRBL 1.1

Status: done. The test program was checked against the fake device and grbl-sim, and run
on the real laser on 2026-11-17. Character counting passes and stays the default.

## Question

Does character-counting streaming keep the receive buffer of the machine full, without
errors, during a long engraving? If it does not, synchronous mode (send a line, wait for
its `ok`) becomes the default.

## What is measured

`stream` in `crates/machine/src/stream.rs` sends the lines of a job and reports, per run:

- replies received and the first `error:N`, if any,
- elapsed time and lines/s,
- bytes in flight (sent, not yet answered): maximum and time-weighted mean. With the
  buffer size `N` given to the streamer, `mean / N` is how full the buffer was kept.

The job is made by `raster_job`: short `G1` moves in relative mode (`G91`), serpentine,
20 mm wide, rows 0.1 mm apart, laser dark (`M4 S0`). It imitates an engraved image
without depending on the laser power.

**Pass:** no error, no timeout, and a mean buffer fill of at least 80 % in the
machine-bound scenario below. **Fail:** anything else, then synchronous mode becomes the
default.

Safety built into the program: the first `error:N`, a read timeout or a closed port stops
the run, and the machine gets feed hold (`!`) and then a soft reset (`0x18`), which also
switches the laser off. It asks for `yes` before it starts.

## Results without the machine

| Where | Job | Mode | Time | Mean in flight | Notes |
| --- | --- | --- | --- | --- | --- |
| fake laser (buffer 128), 150 µs per line | 5,005 lines | counting | 0.75 s | 125.5 B (98 %), max 128 | 0 errors, no overflow |
| fake, replies delayed by 2 ms | 305 lines | counting | 0.045 s | 121.9 B | |
| fake, replies delayed by 2 ms | 305 lines | synchronous | 0.67 s | 8.4 B | 15 times slower |
| grbl-sim (buffer 128) | 1,005 lines, 0.5 mm at F6000 | counting | 18.8 s | 123.3 B (96 %), max 128 | 0 errors |
| grbl-sim | 1,005 lines, 0.5 mm at F6000 | synchronous | 19.7 and 20.5 s | | the simulator is the bottleneck |

What this shows: counting hides the delay of every reply (the fake test), and it keeps the
buffer about 96 to 98 % full. It does not prove anything about the laser, whose receive
buffer size is not known (Grbl_ESP32 does not report it), and the fake and the simulator
are not the laser's firmware. grbl-sim runs at about real time, so its times say nothing
about speed.

### Problems with grbl-sim found on the way

Both are the simulator's (GPL, external) behaviour, not the machine's:

- It reads input with `getchar()` but checks for it with `select()`, so with buffered
  stdin it holds a reply back until the next write. It runs behind `stdbuf -i0 -o0`.
- It prints the `\r` and the `\n` of a reply separately, so a debug line from its other
  thread can land between them: `ok\r4125, 0, 0, 3600000.000000`. A client that compares
  the line to `ok` loses that reply. `is_ok` in `stream.rs` accepts it. This made about
  5 of 34 counting runs time out before the fix and none of 40 after it.
- In synchronous mode it still loses input now and then (3 failures in 22 runs: two
  timeouts and one `error:2`, a number with a missing character). Counting mode had none
  in 40 runs. The CI test uses counting mode only.

## Real laser

Run by the maintainer on 2026-11-17 with `run-e3.sh` (static x86-64 binary built by
`scripts/package-e3.sh`, port at 115200 baud, receive buffer assumed to be 128 bytes). The
raw output is in `docs/experiments/e3-laser-20261117.txt`. The job is laser dark (`S0`),
20,005 lines per run.

| Run | Mode | Segment, feed | Errors | Time | Lines/s | Mean fill | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | counting | 0.5 mm, F3000 | 0 | 226.0 s | 89 | 98 % (125.8 B) | motion alone about 196 s |
| 2 | sync | 0.5 mm, F3000 | 0 | 226.1 s | 88 | n/a (mean 8.5 B in flight) | same time as counting |
| 3 | counting | 0.05 mm, F6000 | 0 | 31.7 s | 631 | 96 % (122.8 B) | motion alone about 10 s |
| 4 | sync | 0.05 mm, F6000 | 0 | 60.1 s | 333 | n/a (mean 9.5 B in flight) | 1.9 times slower than run 3 |

Nothing was lost. The head's position at the start of runs 2, 3 and 4 is exactly the sum of
the moves of the runs before it (X 3.5, 7.0 and 9.45 mm, Y 48.7, 97.4 and 102.3 mm), so
every line was executed unchanged. The end of run 4 was not recorded.

What it shows:

- **Run 1 passes**: no error, no timeout, and the buffer was 98 % full on average.
- **With long moves counting is not faster than synchronous mode** (226 s both): a reply
  comes within milliseconds and the machine needs about 10 ms per move anyway. Counting
  matters when moves are short.
- **With short moves counting is 1.9 times faster** (631 against 333 lines/s), because
  synchronous mode pays the round trip of every line.
- **The second scenario was not link-bound as predicted.** The buffer stayed 96 % full, so
  the machine, not the 115200 baud line (about 1,280 lines/s), was the limit. It took
  31.7 s for a path that needs 10 s: the laser handles about 630 moves per second. For image
  engraving that caps the speed at about 630 times the pixel length, for example 63 mm/s
  at 0.1 mm per pixel, unless neighbouring pixels are merged into longer moves. This
  matters for the engraving milestone.
  *Added 2026-12-23:* the limit is not a number of moves per second but the planner, which sees 15 moves
  ahead and must be able to stop within them: 0.75 mm at 800 mm/s². `machine::time` counts 225.8 s and 31.7 s for these runs.
- The buffer size of 128 bytes was assumed, not measured. 80,020 lines without an error and
  with exact positions do not prove it is right, but they show it is not too large.

The laser has homing enabled (`$22=1`) but no limit switches, so after power-up GRBL sits in
**Alarm** and refuses all G-code with `error:9`. The first attempt on 2026-11-17 failed
exactly like that, on line 1. `$X` does not end it: the board then reports
`[MSG:Check door]` and stays in the **door state** (`<Door:0|...>`) although the laser has
no door. In that state it ignores every line without a reply (even a blank one, which
is why an earlier version of the program timed out) and answers only `?`. A soft reset
(`0x18`, what the Stop button of LightBurn does) takes it to `Idle`, and `$X` then
answers `ok`. So the sequence is alarm, `$X`, door, reset, idle.

The program looks at the status first and leaves a machine in alarm or in the door
state alone, with an explanation. `UNLOCK=1 ./run-e3.sh /dev/ttyUSB0` (or `--unlock`
by hand) lets it send `$X` and a soft reset as needed. Both skip the machine's own lock,
so check that the head is free. `./stream_test --port PORT --probe --send TEXT ...` only
listens and sends `\n`, `?`, `$I` and what you give it (`\n`, `\r`, `\xNN` allowed),
and prints the raw answers, to find out what a machine does.

The same runs by hand, one command each:

```
# 1 and 2, machine-bound: 0.5 mm moves at F3000 take about 10 ms each, longer than a
#   line needs on the wire, so the buffer should stay full
./stream_test --port /dev/ttyUSB0 --mode counting
./stream_test --port /dev/ttyUSB0 --mode sync

# 3 and 4, short moves: 0.05 mm at F6000 would need about 2,000 lines/s, more than the
#   115200 baud line carries (about 1,280 lines of 9 bytes per second). The measurement
#   showed the machine, not the line, is the limit (about 630 lines/s)
./stream_test --port /dev/ttyUSB0 --mode counting --segment 0.05 --feed 6000
./stream_test --port /dev/ttyUSB0 --mode sync --segment 0.05 --feed 6000
```

(From the sources: `cargo run --release -p machine --example stream_test -- --port ...`.)

Keep `--rx-buffer` at its default of 128. Never raise it to see what happens: an overflow
loses bytes silently and the machine then runs corrupted G-code. Opening the port may
reset the board, the program waits 2 s for that. If it reports that the machine does not
answer, check `--baud`. Ctrl-C does not stop the machine, use its own stop.

Paste the printed output here:

| Run | Mode | Segment, feed | Errors | Time | Mean fill | Notes |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | counting | 0.5 mm, F3000 | | | | |
| 2 | sync | 0.5 mm, F3000 | | | | |
| 3 | counting | 0.05 mm, F6000 | | | | |
| 4 | sync | 0.05 mm, F6000 | | | | |

## Decision

Character counting with a window of 128 bytes is the default way of streaming to GRBL.
The criterion of run 1 (no error, mean fill at least 80 %) is met, and with short moves it
is almost twice as fast as synchronous mode. Synchronous mode stays available as the
careful fallback for a firmware that reports a smaller buffer or misbehaves.

Open for later: measure the real buffer size of the laser safely, and in milestone 4 check
that the postprocessor merges equal pixels so that the 630 moves per second are not the
limit of image engraving.

## Notes from the driver tests (Milestone 2, P2)

Two more quirks of grbl-sim, found when the driver talked to it:

- It stops answering for good (even `?`) after a burst of `?` bytes sent between the lines of a
  job (every 100 ms). With a poll every second it is stable. The real laser is not known to do it.
- It also stops answering while its planner is full (16 blocks) and a slow feed keeps the head
  busy. Tests that pause or stop a job there use a job of 15 lines.

GRBL numbers the hold: `Hold:0` is a hold that is complete, `Hold:1` one that is still slowing
down. A soft reset in `Hold:1` loses the position and the machine goes into alarm, so the driver
waits for `Hold:0` (at most one second) before it resets.
