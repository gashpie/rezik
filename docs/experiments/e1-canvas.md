# E1: Canvas in Tauri on Linux

Status: done on 2026-11-17, on the maintainer's machine. WebKitGTK passes, and Tauri stays
the main client.

## Question

Does WebKitGTK draw 10,000 paths while panning and zooming at 30 frames per second or more?
If it fails, the browser becomes the main client and Tauri only starts the server.

## What was measured

The page of the application (`ui/src/Bench.svelte`, `ui/src/bench/`) draws a synthetic scene
through a scripted movement and times the frames. Run it with `VOJETO_MODE=bench:N:flush` (N
seconds per phase, `:flush` as explained below) on the built application, or press the button of
the page.

- **Scene S1 (the criterion):** 10,000 paths of 20 points each (a random walk with steps of
  1 to 6 mm), on 5 layers, in an area of 1000 x 600 mm. The 20 points per path are an assumption,
  real paths made of curves and text will have another number. **S2 (informative):** the same
  with 100 points per path, about a million segments.
- **Three ways to draw it:**
  - `naive`: every path is stroked on its own (10,000 `stroke` calls),
  - `batched`: one path and one `stroke` per layer, built again in every frame,
  - `path2d`: one `Path2D` per layer, built once; a frame only sets the transform and strokes.
  The line is one CSS pixel wide at every scale.
- **Three movements,** 5 s each after 1 s of warm-up: **pan** (the centre of the view runs round
  an ellipse), **zoom** (the scale goes between 0.5 and 4 and back), **pan and zoom** together.
- **Timing:** the timestamps of `requestAnimationFrame`; the report gives frames per second, the
  99th percentile of the frame time, the number of frames over 33.3 ms and the time of the drawing
  calls.
- **Flush:** a browser may only record the drawing calls and paint later, so that the frames look
  faster than they are. With `flush` every frame reads one pixel back, which makes the browser
  paint it before the frame ends. The runs with flush are the ones that count. The runs without it
  are kept to show the difference (S2 with `path2d`: 52 fps without, 40 fps with flush).

**Pass:** at least one way to draw keeps 30 fps or more in pan, zoom and pan-and-zoom on S1.

## Machine

AMD Radeon RX 470/580 (Polaris), Mesa 26.2.5, Hyprland on Wayland, WebKitGTK 2.54.1, Tauri 2,
debug build of the application, display of about 59 Hz. The window was tiled by Hyprland, so
the canvas was 950 x 1046 CSS px at `devicePixelRatio` 1. The user agent says X11; which backend
GDK really used was not checked. Whether the canvas was rasterised on the GPU was not determined
either.

## Result (with flush, raw output in `e1-canvas-run-flush.txt`)

Scene S1, frames per second (time of the drawing calls in ms in brackets):

| Way to draw | Pan | Zoom | Pan and zoom | Verdict |
| --- | --- | --- | --- | --- |
| `naive` | 23.7 (39.9) | 25.2 (37.7) | 26.2 (36.5) | fails |
| `batched` | 36.7 (26.7) | 36.5 (26.9) | 35.9 (27.4) | passes, with little room |
| `path2d` | 60.0 (6.0) | 60.0 (6.2) | 60.0 (6.2) | passes, at the speed of the display |

Scene S2 (about a million segments, informative): `naive` and `batched` reach 6.6 to 7.8 fps,
`path2d` reaches 39.5 to 39.8 fps.

Without flush (`e1-canvas-run-noflush.txt`) the numbers for S1 are about the same for `naive`, about 40
fps for `batched` and 60 fps for `path2d` with a drawing call of 0.1 ms, which shows that the
browser only recorded the calls.

## What it means

- **Drawing every path on its own does not work** at 10,000 paths, and one stroke per layer
  built in every frame is only just enough. The way to draw is a cached `Path2D` per layer, with
  the view applied by `setTransform`.
- The 60 fps of `path2d` is the ceiling of the display, so the real speed is not known, only that
  it is not below it. The heavier scene S2 still gives 40 fps.
- **Not measured:** the cost of building a `Path2D` again when the user edits a path (the editor
  will have to rebuild only the layers that changed), curves and text instead of polylines,
  selection and hit testing, real mouse input (the page has an interactive view with a live fps
  counter, switched on by the checkbox "Interactive view"; I did not judge it), Windows and macOS.

## Decision

WebKitGTK passes, so Tauri stays the main client and the fallback (the browser as main client)
is not needed. The editor draws every layer as a cached `Path2D` and strokes it with the view
transform; a path per `stroke` is out. The estimates of milestones 3 and 8 do not need to be
recalculated because of E1.
