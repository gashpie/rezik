# E3: Streaming to GRBL 1.1

Status: the test program is written and checked against the fake device and grbl-sim.
**The run on the real laser is still to be done by the maintainer.** The decision at the
end is open until then.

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

## Real laser (to be filled in by the maintainer)

Park the head with free space of at least 20 mm to the right and 10 mm up. The program
moves the head by that much from where it stands, the laser stays dark (`S0`).
Find the port (for example `/dev/ttyUSB0` or `/dev/ttyACM0`; you may need the `uucp`
group), then:

```
# 1. machine-bound: 0.5 mm moves at F3000 take about 10 ms each, longer than a line
#    needs on the wire, so the buffer should stay full
cargo run --release -p machine --example stream_test -- --port /dev/ttyUSB0 --mode counting
cargo run --release -p machine --example stream_test -- --port /dev/ttyUSB0 --mode sync

# 2. link-bound: 0.05 mm moves at F6000 need about 2,000 lines/s, but 115200 baud
#    carries about 1,280 lines of 9 bytes per second
cargo run --release -p machine --example stream_test -- --port /dev/ttyUSB0 --mode counting --segment 0.05 --feed 6000
cargo run --release -p machine --example stream_test -- --port /dev/ttyUSB0 --mode sync --segment 0.05 --feed 6000
```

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

Open until the table above is filled in. If run 1 has no error and a mean fill of at
least 80 %, character counting stays the default. If not, synchronous mode becomes the
default, and the driver of milestone 2 is built that way.
