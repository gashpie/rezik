# Rezik: architecture and decisions

This file holds what cannot be read from the code: decisions already made,
constraints of the target machines and the order of work. Milestone details
live in `docs/milestones/`.

"Rezik" is Esperanto for "small path", from *vojo* (way). It refers to the toolpath.

## What it is

An application for preparing and sending jobs to three kinds of machines:

- a cutting and drawing plotter,
- a diode laser engraver,
- a CNC mill.

It contains an editor with layers, 2D CAM for all three machine types, nesting,
a material library, and a server that sits next to the machine. 3D CAM may come
later; the toolpath format already carries a Z axis for that reason.

## Client and server

The client does the editing and the CAM and produces a finished toolpath. The
server converts the toolpath for one concrete machine and streams it over a
serial line. A job therefore keeps running when the client disconnects.

```
client (editor, CAM, nesting)
   -> toolpath (common format, over WebSocket)
      -> server (job queue, postprocessor, streaming)
         -> USB serial -> machine
```

- The machine needs only USB. Networking is the server's job, never the firmware's.
- `rezik-server` is a program of its own, the only one that opens a serial port, and the desktop
  application is only its client, also on the same computer (milestone 8; until then the
  application had the server inside).

## Crates

Names are working names.

| Crate | Contents | Runs in |
| --- | --- | --- |
| `geom` | curves, offsets, booleans, spatial index | client |
| `doc` | document model, commands with undo, project format | client |
| `text` | the curves of a text in a font, overlapping letters joined | client |
| `cam` | laser, plotter and mill operations | client, possibly server |
| `nest` | nesting: the parts of a drawing, their layout, its check | client |
| `toolpath` | common toolpath format | client and server |
| `post` | G-code and HPGL postprocessors, output transform | server |
| `machine` | transports, GRBL and HPGL drivers, streaming, fake devices | server |
| `server` | API, job queue, configuration, the key | next to the machine |
| `ui` | Svelte client | Tauri |

## Design decisions

- **A layer is an operation.** A layer carries one operation and its parameters.
  From an SVG, a layer is the id of the outermost group that has one (an Inkscape layer); a
  path outside of such a group is on the layer `""`. Until the project format exists (milestone 3),
  the operations of a drawing are in an `operations.json` next to it.
- **A job runs from a work zero.** The laser has no homing, so the user jogs the head to the corner
  of the sheet and "Set origin" makes that place the zero of G54 (`G10 L20 P1 X0 Y0`), which is the
  origin of the drawing. The G-code is absolute (`G21 G90 G54`), every position rounded to a
  micrometre on its own. GRBL keeps G54 when it is switched off, so Start, the outline and "go to
  origin" are possible only after the origin was set in this connection to the machine; a new
  connection forgets it. (Until milestone 4 a job started where the head stood, with relative
  moves.)
- **The outline** of a job is G-code that the server makes with the job (`post::outline`): rapid
  moves with `M5` around everything that burns, without the dark moves of an overscan. It runs as a
  job of its own, so it shows its progress and can be stopped, and then the job is ready as it was.
- **Where the head is from the origin** comes from the machine: the driver reads `WCO` of the
  status reports, which GRBL sends now and then and after a change, and the server takes it from
  the position of the machine. It is in the coordinates of the machine, not of the drawing.
  The ring on the drawing turns it back with the profile (`headAt` in the UI). The driver of the plotter says where the head
  should be by the pace of the commands, only while a job runs.
- **The operation of a layer** (from milestone 4) is a cut, a fill with lines or the engraving of
  images. An image is an object of the document and is base64 in the project file (version 2).
- **Engraving** (`cam::raster`): the place of an image in the drawing is covered with a grid of
  square cells of 1 / lines per millimetre, and a cell has the shade of the pixel under its centre,
  so an image may be scaled and turned like any object. Every row that burns is one raster line of
  the toolpath (which has a feed since version 2 of its format), from its first burning cell to its
  last, and every other line runs back. With an overscan the head runs past both ends with the laser
  dark. The G-code of a line is one `G1` for every run of cells of equal power, dark ones too, with
  `M4`, so that the power follows the speed at the ends of a line.
- **Filling** (`geom::hatch`): the closed shapes of one object are filled with parallel lines by the
  even-odd rule, so a path inside another of the same object is a hole (the letter O), and two
  objects that overlap are each filled whole. The lines lie on a grid from the zero of the drawing,
  not from the shape, so shapes that touch are filled as one. Every other line runs back.
  A laser can fill with rings along the outline instead (`cam::rings`, the offsets of the pockets): from
  the middle out, one area after another, the first ring half a gap from the edge.
- **The order of cutting** (`cam::order`): within a layer a path that lies inside a closed one is
  cut before it, so that a hole is cut while the sheet still holds the part, and of the paths that
  are free the one that starts nearest to the head is next. An open path is cut from its nearer end;
  a closed one always starts at its first point. The order of the layers is the user's and is kept.
- **Homing is sent only where the configuration allows it** (`homing = true`, off by default) and
  after a confirmation, because none of the maintainer's machines has working limit switches. The
  server refuses it otherwise, and the UI does not show the button. GRBL says nothing while it
  homes, not even to `?`, so the driver does not take that silence as a lost machine (for up to
  three minutes). After homing the origin must be set again.
- **An alarm** (`ALARM:9`) is passed on with its number, which the state of the server holds for as
  long as the machine is in the alarm, and the UI says in words what it means
  (`ui/src/lib/alarms.ts`). An alarm during a job ends the job as failed, with a reset.
- **The protocol between the UI and the server** is JSON for control messages, with TypeScript types
  made by `ts-rs`, and a binary frame for a toolpath in the format of the `toolpath` crate. One job runs
  at a time, and it goes on when the client disconnects.
- **Toolpath coordinates keep the orientation of the document.** An SVG has y pointing down,
  and the toolpath keeps it. Flipping axes, the origin and the scale belong to the machine
  profile and the postprocessor, not to CAM. One SVG user unit is a pixel of 1/96 inch, and the
  core turns it into millimetres.
- **SVG import leaves text out** for now: it needs fonts, which differ from machine to machine,
  and that would make the output unrepeatable. `usvg` is used with `default-features = false`.
  Text comes with `rustybuzz`.
- **Document model lives in the Rust core.** The UI only draws it. An object is
  its original curves plus an affine matrix; the matrix is baked in only for CAM.
- **Every edit is a command with an inverse**, which gives undo and redo. One gesture of the mouse
  is one step of undo: the UI draws the gesture on its own and sends the command when it ends.
- **Curves are divided into segments only after the matrix is applied**, so that the tolerance of
  0.01 mm holds for an object at any size. The order of the layers is the order of cutting.
- **A project is one JSON file** (`"format": "rezik-project"`, with a version) with the layers and
  the objects, curves as SVG path data. The machine profile is not in it; it is in `rezik.toml`.
- **One core-call layer in the UI.** Behind it can be Tauri or WebAssembly, so the
  same UI can run in a browser. It is `ui/src/lib/core.ts`, the only file that imports
  Tauri; a test guards that.
- **The Tauri shell is a separate Cargo workspace** in `ui/src-tauri`, so the GTK and
  WebKit dependencies stay out of `cargo build --workspace` and of the three-platform
  matrix of the core. It has its own CI job.
- **Toolpath format** carries moves with Z, power and tool. It also has a raster
  line primitive with an array of power values, so that image engraving does not
  explode into millions of segments.
- **Machine profile and output transform.** Axis swap, axis direction, origin and
  calibration scale for X and Y belong to the machine profile. The postprocessor
  applies them last, in this order: swap the axes, invert, scale. Every position is
  absolute from the origin and rounded on its own (to a micrometre for G-code, to a unit of
  0.025 mm for HPGL), so that the rounding error never adds up. A toolpath that leaves the
  plane is refused by the postprocessors of the laser and the plotter, which have no Z axis.
- **Stop is three steps:** feed hold, power off, soft reset.
- **CAM can run in WebAssembly** (experiment E2; a browser client is no longer planned,
  `docs/experiments/e2-wasm.md`): nesting, offsets and the toolpath crate build for
  `wasm32-unknown-unknown`, jagua-rs and sparrow through `wasm-bindgen`. The server can
  compute it too. The core crates stay buildable for that target, which a CI job checks.
- **The canvas draws every layer as a cached `Path2D`**, stroked with the view transform
  (experiment E1, `docs/experiments/e1-canvas.md`). One `stroke` per path is too slow in
  WebKitGTK at 10,000 paths.
- **Streaming is character counting** with a window of 128 bytes by default, measured on
  the laser (experiment E3, `docs/experiments/e3-streaming.md`). Synchronous mode is the
  fallback. The laser handles about 630 short moves per second.
- **The GRBL driver** (`machine::grbl`) owns the port in a thread and talks through channels:
  commands in, events out. Connecting only looks at the machine (`?`, and `$I` where the
  machine accepts it); nothing is unlocked or moved unless a command says so, and a job starts
  only in the idle state. **A machine is lost when it says nothing at all** for the silence
  limit (5 s). A late `ok` is not silence, because `?` is answered at once in every state.
  **Stop** is a feed hold, a wait until the report says `Hold:0` (`Hold:1` is still slowing
  down, and a reset then loses the position and puts GRBL into alarm), and a soft reset.
- **The feed and the power of a job that runs** are changed by the real-time bytes of GRBL (`0x90` to `0x94`, `0x99` to `0x9D`),
  one step for a command, because GRBL keeps such a byte as a flag and two that come together count once. The state shows
  what the machine reports (`Ov:`) and not what was asked for. The driver goes back to 100 % at the start of every program. The hub then counts the
  time of the program anew with the feed of now (`Clock::recount`): rapids and corners do not get faster with it. The speed of a spindle is
  offered only when the settings say that it follows the program (`spindle_control`).
- **The server** (`server`, milestone 8) listens on the port 7878 of every address and speaks one
  WebSocket, `/ws`, with JSON control messages and a binary frame for a toolpath. A single task, the hub, owns the
  driver, the uploaded job and the state, and publishes the state through a `watch` channel. A
  client only asks and watches, so a job goes on when a client leaves, and a client that joins
  gets `Hello` and the whole state at once. A command that cannot be done is an `Error` for the
  client that sent it, and a refusal by the machine goes to everybody. The first message holds
  the version of the protocol. `ui/src/lib/protocol.ts` is made from the Rust types and guarded
  as a snapshot. A server with `fake = true` has only fake machines and never opens a real port; with
  `pictures` they take real time and draw what they did (`scripts/dev.sh`). Fake machines (`fake:laser`, `fake:mill`, `fake:plotter`, with test options after a
  `?`) are offered and accepted only when the configuration says `fake = true`.
- **Who may use the server** (milestone 8): a client on a loopback address, and one from the network that
  gives the key of the server (`/ws?key=`; the application keeps the address and the key, and for people the name of the user or the one from reverse DNS), over plain HTTP in the home network only. A page in a
  browser is refused by its `Origin`. `remote_motion = false` refuses all that moves the machine from
  another computer, but never Stop, Pause, the end of a jog or less feed and power. Only the connection that uploaded a job
  may start it.
- **The server stops the machine before it ends** (`Server::stop_machine`): on SIGTERM, on Ctrl+C and
  when Windows shuts down. Nobody else would switch the spindle of a mill off.
- **A machine has a kind, and several machines are set up** (milestone 6, version 4 of the protocol):
  `grbl-laser` or `hpgl-plotter`. The configuration holds a list (`[[machines]]`) and which of them is
  worked with (`selected`); a file of the release 0.1 with one `[machine]` is read as one laser. One
  machine is connected at a time, and the list and the choice change only while none is. The kind
  chooses the driver and the postprocessor in the hub, and the state tells a client what the machine
  can be asked to do (`Abilities`: jogging, an origin of the application, unlocking), so that the UI
  offers only that.
- **The mill is a third kind, `grbl-mill`** (milestone 7, version 5 of the protocol), with the driver
  of the laser. Its `power_max` is the highest speed of the spindle (`$30`), and homing is off when it
  is added, because `$H` drives the axes of the maintainer's mill into their stops
  (`docs/machines/mill.md`).
- **The zero of Z** is set by hand (`G10 L20 P1 Z0` where the tip touches the material) or with
  the probe: `G90 G38.2` to an absolute target 25 mm under the tool at 60 mm/min, and on `[PRB:...:1]`
  and its `ok` the touch becomes the thickness of the plate above the zero. The driver waits for the
  answer in its loop and not in a blocking read, so that Stop still works while the tool goes down.
  A probe that touches nothing ends in `ALARM:5`. A mill without one has `probe = false` in its settings:
  the application hides the probe and the server refuses `ProbeZ`. A jog in Z sends `Z` only when it is not 0, so the
  way to the origin keeps the height of the tool. The state says whether the zero of Z was set in
  this connection (`z_set`), as for the origin.
- **The cutters belong to the mill** (`tools` of its settings, `[[machines.tools]]` in the file): a
  number, a name, a shape (flat, ball, V with its angle), the diameter, the feed, the plunge feed, the
  speed of the spindle (at most `power_max`) and the depth of a pass. A layer names a tool by its
  number, so a project stays the same when a cutter is set up anew.
- **The CAM of the mill** (`cam::mill`, milestone 7) works in 2.5D: Z is 0 at the top of the
  material and goes down. A layer has a third setting, `mill` (project format 4): an outline outside
  or inside the closed shapes at the radius of the tool, on the line, a pocket, drilling or
  engraving, with a depth and tabs. The tabs of a layer are a number, placed evenly along the way of
  the tool; an object whose tabs were edited has its own (`Object::tabs`), as points on its curves
  before the matrix, so they go with it and do not depend on the tool, and each is cut where the way
  comes nearest to it. The laser has tabs too (`cam::tabs` is common to both): it goes dark over them at
  the same speed (`S0`), and its automatic ones come with every change of the document. The width of the beam (`Cut::kerf`, a value of the
  material) moves every closed path on its own by half of it (`cam::kerf`), so that nothing merges or is lost: a hole narrower than the
  beam is cut as drawn. Parts and holes are told apart within a layer, as for the mill.
  A lead-in (`cam::lead`) is looked for at the corners of a way: straight from the waste, and only where half the width of the beam stays free
  of every curve that is cut. Offsets come from cavalier_contours (experiment E4), each ring of
  a pocket from the shape itself so that no error adds up; arcs are divided within the tolerance of
  the import. A ramp (`Moves::sink`) goes round and
  round on a closed way and there and back everywhere else, always back to where it began, so nothing is left behind it. The finishing pass goes down beside the wall
  in the cut that is there; a way that the cuts do not go along everywhere is cut in passes instead, never at the full depth at once.
  The direction is conventional milling unless a layer
  says climb, because a light machine with play grabs less that way. With `M3` the material is on the left of
  the tool **on the table** for conventional milling. The axes of the profile can turn the drawing over
  (`invert_y`, because y of a drawing goes down), so CAM is told whether they do (`Mill::mirrored`). Passes are equal, at most the depth
  of a pass of the tool apart. A pocket goes from the middle out and moves from ring to ring in the
  material only when the straight way keeps the radius from every wall. Every move sideways above
  the material is at the safe height, and a tool change (`Op::Tool`) comes with the tool up.
- **The G-code of the mill** (`post::mill`) is one program per tool: the toolpath is divided at every
  `Op::Tool`, so the tool is changed by hand between two programs and not by `M0` inside one. A
  program starts with `M3 S` of its tool and a wait of 3 s for the spindle, and ends with `M5`. X and
  Y go through the profile as for the laser; Z is written as it is. A rapid move goes up before it
  goes sideways and sideways before it goes down, and the first move of a program goes up first,
  because the tool may stand on the material after its zero was set.
- **A change of the tool** is a state of the job in the server (`Job::ToolChange`), not `M0` in the
  G-code: GRBL in a feed hold allows no jog, and the new tool needs its zero of Z. The server sends
  one program per tool; after one finishes it forgets the zero of Z and waits. `Continue` sends the
  next program once the zero is set again; `Stop` ends the job there. A mill starts a job only
  with the zero of Z set in this connection.
- **The preview of a job of the mill** is drawn from what the core says of it (`cam.mill_preview`):
  the cuts by depth, the time and the layers that cut nothing. It is a view from above, with no
  simulation of the material that is taken away. The thickness of the material is for the
  warnings, the colours and the depth of a layer that goes `through` it. The calibration guide engraves its pattern with
  a tool of the mill a few tenths of a millimetre deep, and computes the profile as for the laser.
- **Every driver has one interface** (`machine::driver`): the commands it is given, the events it
  tells and its handle. The words are those of GRBL; a machine that knows less never tells some events
  and answers a command that it cannot do with `Rejected`.
- **The driver of the plotter** (`machine::hpgl`) only writes. The plotter (`docs/machines/plotter.md`)
  has no flow control and never answers, so the driver sends one command and waits the time that its
  move takes at the speed of the machine, which is a setting (`speed`, mm/s) that must match the panel
  of the plotter (or is sent as `VS` after `IN;`, for one that takes it: `speed_control`), and the time to lift or lower the tool (`tool_time`, ms) when the command changes
  that. Without that time the driver got 4 to 5 s ahead of a fill of short lines on the real
  plotter, and a pause came that late; its memory took it, and with many commands in it the plotter
  cut two corners of a square round (it likely smooths the moves that wait). The plotter tells no state and no position: the origin is set and the head is moved on the
  panel. Stop and pause end the sending (a stop also sends the tool up); what the plotter already has
  is still carried out. A lost machine is known only from a write or a read that the system refuses.
- **HPGL** (`post::hpgl`) is made from the same toolpath and the same profile as G-code: `IN;`, then
  one `PU x,y;` or `PD x,y;` per move, absolute, in units of 0.025 mm. A job is moved so that nothing
  of it lies below the origin of the plotter, so an inverted axis mirrors the job within itself. A
  raster, a tool change and a move off the plane are refused.
- **A DXF is moved to its corner**: the drawing may lie anywhere (a map at millions of metres), so its page is the rectangle around its curves. Numbers over 10⁹
  and more than 200,000 entities (blocks in blocks) are refused, so that a damaged file does not stop the window.
- **A text is an object with curves** and, beside them, with what they were made of (`Object::text`). Everything that cuts knows only the
  curves, so a project does not need the font. x = 0 of the curves is where the lines are aligned to and y = 0 is the first line, so
  a changed text stays in its place. A change takes the scale of the matrix into the height: the user sees the height that will be cut.
- **Work that is not saved is copied** (`ui/src-tauri/src/backup.rs`) 2 s after a change into the data directory of the
  application, into a directory that each window holds with a lock of the system. A copy in a directory that nobody
  holds was left by a crash, and the next start offers it. The core has no timer for it: the UI says when.
- **A material is chosen once for a job** (`stock` of the document, project format 6), and not for a layer: one sheet lies on
  the machine. The values are still kept in every layer, so that a project cuts the same without the library and on
  another computer, and CAM knows no materials. `own` of a layer says that they were set by hand. The library is kept by the server for each
  machine as rows that it does not read; `ui/src/lib/materials.ts` finds the row for a layer. The layers are filled only when the
  user does something (chooses, saves, adds a layer) and with it in one step of undo, never because the library
  has changed: a project that is opened keeps its values and says that the material has others.
- **A layer has settings for each kind of machine** (milestone 6, the project format 3): `cut` for the
  laser and `plot` for the plotter (on or off, a knife or a pen, the passes, a fill for the pen). The
  client makes the toolpath for the machine that is worked with (`cam::plan_document` or
  `cam::plan_plot`), and for a knife it takes the offset of the blade and the overcut from the settings
  of the machine. **The way of a drag knife** (`cam::knife`) is made in millimetres of the drawing,
  before the profile: the holder goes ahead of the tip by the offset, past every corner, and turns the
  blade there in an arc around the corner; the direction of the blade is carried from cut to cut.
  A job of the knife may get a weeding frame (`cam::frame`), cut last, and a long job from a roll is
  done panel by panel along the feed (`cam::Panels`), which changes the order of the cuts and divides
  no path.
- **The settings of the machine belong to the server** (milestone 5, version 3 of the protocol): the
  port and its speed, the directions of the axes, the scale, the full power, the speed of jogging and
  whether it may home. The state holds them, a client changes them with `SetSettings`, and the server
  writes them into the configuration file that it was started with before it uses them. The file is
  then written by the application, and comments added by hand are lost. A change is refused while a job
  runs and drops an uploaded job, whose G-code was made for the old settings. A test run of the
  application never writes the file.
- **Failures that a user can do something about have a kind** (`Fault` of the protocol, milestone 5):
  a port that is not there, that the user may not open or that another program holds, a machine that
  does not answer like GRBL, and a line that broke. The client has a text for each kind in the language
  of the user and shows the message of the server, in English, as the detail. The driver says in which
  way a machine is lost (`driver::Lost`: silent or broken). On Linux a port is listed by its name in
  `/dev/serial/by-id/` when it has one, and the port on which a machine answered is written into the
  configuration.
- **The time of a job is counted from its lines, by the server** (`machine::time`), as GRBL plans them: with the acceleration, the
  highest speeds and the corners of the machine (`$$`, read when connecting) and only as many moves ahead as its planner holds.
  An answered line says where the machine is, less the moves that wait in the planner, and what is left is corrected by how
  fast the machine was so far (`server::clock`). A pause and a change of the tool are counted apart. The time of a job is
  not known to the application before it is made; only the preview of the mill guesses it, without the acceleration.
- **Cutting around a print** (`cam::sheet`, `doc::print_svg`) lays the finished toolpath on the sheet by the one linear map that fits the four
  marks best; a mark that was missed shows as a rest that no such map takes away. The marks are the corners of what is drawn, computed in the UI, and go with every command, so the core keeps nothing about a
  sheet. The laid toolpath begins with `Op::Origin`, the place of the drawing at the origin of the plotter: without it a job is moved into the corner of the plotter, with it a job that does not fit there is
  refused. `Aim` of the protocol sends the raised head to a place; the plotter says nothing, so the place is known only because it was sent there.
- **A V bit is led through the middles of the circles that touch the outline** (`cam::vcarve`, experiment `e6-vcarve.md`), each found straight from the
  pieces of the outline, and not along a diagram of the whole shape (a medial axis). The way around an outline is then one closed line without lifts.
- **A job that was broken off goes on from the lines that were sent** (`post::Way`, `server::broken`), and not from the drawing, which may be
  another one by then. A place is so many mm of work into the job. It is found from the last place of the head, among the lines that the
  planner may still hold and those just behind them; when more passes lie there it is the earliest, and when the head is on none of them the earliest line that the
  machine held: something may be done twice, never left out. The rest is made of the state that the lines before the place have
  set, a way there with the tool up or off, and the lines after it. The job is written beside the configuration when it starts
  (`last-job.json`), and how far it is every 2 s (`last-job-place.json`), only what the machine said, from which the place is counted when it is needed.
- **The application connects on its own, not the server** (`auto_connect` of the machine, protocol 8): once for a server and
  for a machine that was chosen in it, only to the remembered port, and never after the machine was connected or lost.
  Locked right after its own connection, GRBL is unlocked once; the origin and the zero of Z are unknown then in any
  case. An alarm with a number, a machine that may home and one on another computer are left to the user.
- **The calibration guide** (milestone 5) cuts a test pattern with the profile of now, and the user says
  which of eight pictures shows how it lies on the table and what its two sides measure. The new
  profile is `profile · seen⁻¹`, computed by `post::calibrate`, which also gives the UI the pattern and
  the pictures, so that a picture cannot mean something else to the UI than to the core. The user
  chooses the long side of the pattern (50 to 2000 mm, the short one is half): the pattern is made
  larger as a whole, and its measures are scaled back to those of 100 × 50 mm before the computation,
  because a scale is a ratio. The pattern is
  a job of its own that takes the place of the job of the drawing. A scale belongs to an axis of the
  machine, so with swapped axes the long side corrects the scale of y.
- **A mistake in `rezik.toml` never stops the server**: a key that it does not know (a file of another
  version) is ignored, and with any other mistake it starts with the default settings, does not write
  the file and says so in its `Hello`, which the application shows in the window.
- **The application keeps the servers it knows** (`ui/src/lib/servers.ts`, milestone 8): this computer
  and those added by address and key, one used at a time. The server sends its state at least once a
  second, and three seconds of silence are a lost connection; the application connects again by itself.
  `ui/src/lib/server.ts` is the only place that opens a WebSocket, and a test guards it. In a test
  mode (`REZIK_MODE`) the server is the one that `REZIK_SERVER` names, never the real one.
- **The editor lives in the shell** (`ui/src-tauri/src/session.rs`, milestone 3): one open project,
  its history, its path and whether it is saved. The UI changes it only with the core commands
  `doc.*` and `project.*`, and every answer is what changed (the objects that changed or went, the
  layers, the revision), so the UI never holds the document. `cam.plan` gives the bytes of the
  toolpath of the document through `core_call_bytes`. The revision grows with every change, an undo
  too, and also across projects, and it says whether the job at the server is the one on the screen.
  The file dialogs and the question about work that is not saved are opened by the core
  (`tauri-plugin-dialog`), in the language that the UI gives with `app.texts`; a test mode answers
  them with a file of its own. Closing the window with unsaved work asks first.
- **Graphics on Linux:** with an NVIDIA card WebKitGTK cannot make its DMA-BUF buffers and the window
  stays empty, so the application sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` when it finds an NVIDIA display
  controller in `/sys/bus/pci/devices` and the variable is not set (found on the laser computer).
- **The editor draws two sets of paths**, one `Path2D` per layer for the objects that are not
  selected and one for the selected ones, made again only when the document or the selection
  changes. While the mouse is down the selected ones are drawn with the matrix of the gesture,
  and the command goes to the core when it is let go (`ui/src/lib/canvas.ts`). With 10,000 paths
  and 100 of them dragged it draws at the rate of the screen (`REZIK_MODE=bench-editor`).
- **The UI of the first cut** keeps its logic out of the components, in modules that are tested
  without a DOM: `lib/controls.ts` is the one place that decides what may be pressed (Start only
  for a connected machine that is idle, with a layer to cut),
  `lib/app.ts` holds the stores and asks `controls` again before it sends anything, and Start is
  a two-step action with a confirmation in the application. The job is made and sent when Start or Outline is
  pressed, never before: the server holds one job, which another client may have replaced. A change of anything
  that it is made of (`jobKey`) takes the question back. The preview of the mill, and of the strip that a beam with a kerf burns (`cam.burned`), is made after every change, in
  the application only. A layer is cut only when the user
  has switched it on, and the job starts from the origin that the user has set, which is the
  origin of the canvas, marked by a cross in the preview. An upload is answered with
  `Uploaded { lines }`, because the state need not change (the same job again). The smoke test
  works the real interface through the DOM (`ui/src/smoke.ts`).
- **The UI stays in HTML (2026-12-23, the maintainer's decision, milestone 10).** A desktop toolkit was
  weighed: what was wrong with the first window was its design, not HTML, and the canvas already draws
  10,000 paths at the rate of the screen. A client in a browser is not planned; the drawing is prepared in
  the desktop application.
- **One window, and what is done next (milestone 10, `docs/design/m10/`).** `lib/next.ts` chooses the one big
  button of the machine from the state of the server, and the panel shows only the parts that the state
  allows. Stop, the state and the position are in the bar at the bottom, which no page covers (Stop is quiet
  only when the machine surely stands, `working` in `lib/controls.ts`): the settings
  and the calibration are pages over the work, not dialogs over the bar. An answer to a question about
  starting counts only after 0.6 s, so that a double click cannot start a machine.
- **One theme** (`ui/src/theme.css`): components use its colours and sizes and have none of their own, and a
  test keeps the contrast of text at 4.5 : 1 or more, in the light and in the dark look. A layer
  whose colour would be lost on the dark canvas (a black one) is drawn lighter there; the document keeps its colour. IBM Plex Sans (OFL-1.1) is packed in, so that the
  window looks the same on every system and needs no network.
- **The origin is at the bottom left (2026-12-21, on the maintainer's word at the check of M7).** As
  in CNC programs (Kiri:Moto, Universal G-code Sender), the head stands at the near-left corner of
  the material, and the drawing lies to the right of it and away from the user. The core keeps the
  coordinates of SVG (y down); the editor counts y up (the ruler and the fields of a selection, which
  give the bottom-left corner), an import is moved up by the height of its page (`session.rs`,
  `in_corner`), and the test pattern of the calibration has its bottom-left corner at the
  origin. The profiles of the machines do not change: the table still shows what the screen shows.
  The functions of the core that read SVG (`cam::document_from`, the regression samples) keep y as
  SVG has it, so their snapshots did not change. A plotter counts from a corner of
  its own and moves the job into it (`post::hpgl`, `shift`); which corner of the drawing that is comes from
  its profile (`startCorner` in `settings.ts`). The cross, the material, an import and a layout are put there, the
  rulers and the fields of a selection count from it onto the material (x to the left from a head at the
  right), and the
  panels of a long job begin there.
- **An image in the UI.** The answers of the core carry only the size of an image; its pixels are
  asked for once (`doc.image`, as bytes) and kept as a small canvas that is drawn with the matrix
  of the object, under every curve. The frame of an image is drawn like a curve of its layer.
- **Holding an arrow of the jog panel** sends a step again and again and a jog cancel when it is
  let go; a click sends one step, which runs to its end.
- **The window is never smaller than 960 by 600 px**, below which the canvas has no room next to
  the panels. The smoke test checks that an imported image is drawn, by the shades of grey that it
  puts on the canvas.
- **The driver adapts to the firmware version the machine reports.** It never
  guesses; when unsure it asks or picks the most careful mode.
- **Jogging uses `$J`.** Releasing the button cancels the move (`0x85`). A jog of the client is in
  mm of the drawing and the server turns it by the profile of the machine, so that right on the
  screen is right on the sheet. No jog is longer than 1000 mm, and a client that holds a button
  sends short jogs again and again and not one long one: the laser has no limit switches, and a
  lost cancel must not run the head into the frame. While it jogs, GRBL refuses G-code (`error:9`).
- **grbl-sim goes silent when it is asked for its status during some moves** (it is two threads
  that share their state with no lock), most often during short fast ones and jogs. The tests on
  it stream their lines and wait for the end of the motion with a dwell (`G4`), which is answered
  only then, and jogging and the outline through the driver, which asks every 200 ms, are tested
  on the fake device.
- **No absolute coordinates are assumed.** See "Machines" below.
- **Nesting** (milestone 9) stands on sparrow and jagua-rs: a strip of a fixed width that is as short as
  possible. That alone fills the whole width of the material, so for the smallest area strips of nine widths are
  solved at the same time, and the best three layouts are pressed together once more in the other direction. The code around them is our own, written from their documentation; plotcut, the
  maintainer's earlier program, is GPL and nothing is taken from it. The solver gets outlines
  simplified to 200 points, because the time to read a shape grows with its points, and a gap that is wider
  by the error of that. Every layout is measured with the real outlines before it is used
  (`docs/experiments/e5-nesting.md`).

## Machines available for testing

All three connect over a serial line.

| Machine | Control | Equipment | Consequence |
| --- | --- | --- | --- |
| Laser | Grbl_ESP32 `1.5C.20220217` (ESP32 port of GRBL, also has WiFi; see `docs/machines/laser.md`) | diode, no homing, no air assist, no Z axis | jobs start from the current position or a manual zero |
| Mill | Two Trees TTC450 Ultra, GRBL `1.1h` vendor build (firmware `1.0.41`; see `docs/machines/mill.md`) | Z probe, spindle controlled by G-code, no working limit switches (vendor sources claim some; `$H` in Universal G-code Sender drove the axes into the stops, so `$21=1` and `$22=1` are unusable as set) | probing and spindle speed can be tested, homing and limits cannot |
| Plotter | SeikiTech SK-870T: HPGL, 9600 baud, no flow control, never answers (see `docs/machines/plotter.md`) | drag knife, fed from a roll; origin, speed and force are set on its panel | data is paced by machine speed; scale needs calibration |

None of the machines has working limit switches. The application must be fully usable
without homing. Basic homing and alarm handling (`$H`, `$X`) is still added in
milestone 4 for other people's machines and is tested on the fake device.

Not supported for now, because there is no hardware to test on: Marlin, plotters
connected as printers, a homing and limits wizard.

## Platforms

- Linux is the main platform for development and testing.
- Windows is built by CI and verified by the community. The first release is unsigned.
- macOS comes after the first public release.
- Phones and tablets are not served: the browser client was given up on 2026-12-22.
- The server runs on Linux (x86_64, aarch64, armv7; one static program with musl) and on Windows.

## Libraries the plan counts on

- Geometry: cavalier_contours, i_overlay, kurbo, rstar (Clipper2 does not run in a browser, see E2)
- Import: usvg; DXF is read by `geom::dxf`, our own, because the crate `dxf` does not say what it leaves out
- Texts: ttf-parser for the outlines, fontdb for the fonts of the computer (only in the desktop shell)
- Nesting: sparrow (MIT), jagua-rs (MPL-2.0)
- Server: axum. A serial port is read in a thread of its own with `serialport` (milestone 2), not with `tokio-serial`.
- Protocol types for TypeScript: ts-rs

sparrow is a git dependency (`https://github.com/JeroenGar/sparrow`). The crate
named `sparrow` on crates.io is an unrelated in-memory database, so never run
`cargo add sparrow`. jagua-rs is on crates.io.

The `clipper2` crate wraps a C++ library, and it builds for WebAssembly only with the
WASI sysroot and then needs a WASI shim at run time (experiment E2), so the client does not
use it. It stays an option for the server.

The project licence is MIT OR Apache-2.0 (chosen by the maintainer on 2026-11-26, `LICENSE-MIT` and
`LICENSE-APACHE`). No GPL dependency may be added.
GPL programs may be used only as external test tools, built outside the
sources and never vendored or linked: grbl-sim (GRBL simulator, built by
`scripts/build-grbl-sim.sh`) and socat (virtual serial port).

`serialport` (MPL-2.0) is a dependency of the `machine` crate (the E3 example and, from
Milestone 2, the driver and the list of ports). It pulls in `unescaper`, which is licensed `MIT OR GPL-3.0-only`. It is used
under its MIT option, so no GPL terms apply. Accepted by the maintainer on 2026-11-17.

Milestone 2, P3 (checked with `cargo metadata` on 2026-11-18, 140 packages in the closure of
`server`): `tokio`, `axum`, `ts-rs` and `tokio-tungstenite` (tests only) are MIT, `toml` and
`futures-util` are MIT OR Apache-2.0. No GPL package appeared. The only licences that name a
GPL are the two already known, `unescaper` (`MIT OR GPL-3.0-only`) and `r-efi`
(`... OR LGPL-2.1-or-later`), both used under MIT. Maintainer approved the list on 2026-11-18.

The shell with the server inside (`cargo metadata` of `ui/src-tauri`, 2026-11-18, 480
packages): again only `unescaper` and `r-efi`, used under MIT, and no other GPL package.

Milestone 3, P4 (2026-11-26): `tauri-plugin-dialog` 2.8.4 (Apache-2.0 OR MIT), approved by the
maintainer, brings `rfd`, `tauri-plugin`, `tauri-plugin-fs` and another `tauri-utils`, all MIT or
Apache-2.0. Still no GPL package beyond `unescaper` and `r-efi`, used under MIT.

Milestone 4, P1 (2026-11-26): `image` 0.25.10 (MIT OR Apache-2.0) with PNG and JPEG only, approved
by the maintainer, brings 14 packages (`png`, `zune-jpeg`, `flate2`, `zlib-rs`, `moxcms` and
others), all under MIT, Apache-2.0, Zlib or BSD-3-Clause. No GPL package. The core still builds for
WebAssembly with it.

Milestone 8 (2026-12-22): `getrandom` (MIT OR Apache-2.0) for the key, and the feature `signal` of `tokio`
with `signal-hook-registry` and `errno` (MIT OR Apache-2.0), both approved by the maintainer.

The licences of the client (`ui/package-lock.json` and `cargo metadata` of
`ui/src-tauri`, 2026-11-17) were checked: no GPL package. `r-efi` is
`MIT OR Apache-2.0 OR LGPL-2.1-or-later` and is used under MIT. MPL-2.0 packages are
`lightningcss` (a build tool, not part of the program) and seven Rust crates of Tauri.
On Linux Tauri links the system GTK 3 and WebKitGTK (LGPL) dynamically.

## Milestones

| # | Milestone |
| --- | --- |
| 1 | Foundation: experiments, workspace, toolpath format, fake device |
| 2 | First cut on the laser: thin slice from SVG to the machine |
| 3 | Editor and project format |
| 4 | Engraving and finishing the laser |
| 5 | First public release |
| 6 | Plotter |
| 7 | Mill |
| 8 | The server and the desktop client apart, over the home network |
| 9 | Nesting and material library |

The project was called Vojeto until 2026-11-26, when another public project of that name was found
(`docs/name-check.md`). Projects saved under the old name still open.

## Open decisions

None. Milestone 8 uses plain HTTP in the home network (`docs/milestones/m8-server.md`).
