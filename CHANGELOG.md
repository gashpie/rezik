# Changelog

What changed for the people who use Rezik, newest first.

## 0.7.0, not released yet

**Update the server and the application together**: one of 0.6.0 does not work with one of 0.7.0. A project or settings
saved by this version do not open in an older one.

- A job can be made of only the selected objects, and it can start in the corner of what is cut instead of the origin of the drawing, on every machine
- Laying out the selected parts takes their holes and engraving along, also when only the outline is selected
- Work that was not saved is offered again after a crash or a power cut, and the menu File has the last projects
- A grid of copies of what is selected, in rows and columns with a gap
- The laser can begin a cut beside the shape (lead-in), and switch the air on and off by layers
- A test of a material on the laser: a grid of squares with other powers and speeds, of which a click saves the best, and a square to measure the kerf
- The mill can go down into the material on a ramp, and take the last bit of the walls in a finishing pass
- Texts: the font, the height, the spacing and the alignment; a double click changes the text later, and letters that overlap are joined
- Import of DXF drawings: lines, arcs, ellipses, splines and blocks, with their layers and units; ends that meet are joined, and what was left out is said
- A job that was broken off, by Stop, a fault, a pulled cable or a power cut, can go on from where it ended or from a place chosen on the drawing
- The plotter can cut around a print: Rezik makes a sheet with marks for the printer, you show it the marks on the printed sheet, and the cut is
  laid on it also when it is crooked or the printer stretched it
- The mill can carve letters and other shapes with a V bit, with sharp corners
- A dark look: the moon at the top right, or as the system has it
- The icon of the settings is a gear
- The machine connects on its own to the port that it was on, and a machine that is locked then is unlocked (can be switched off
  in its settings). The server and the application must both be of this version
- No more "Prepare job": Start and Outline make the job of the drawing on their own, and the cuts of the mill are shown
  as the drawing changes
- The time that is left is counted down while a job runs, for every machine and with its real acceleration, and at the end it
  is shown how long the job took
- A ring on the drawing shows where the head is, also while a job runs
- The material and its thickness are chosen once, above the layers, and every layer has its values from it. A layer with no
  values is red and nothing starts; a layer may have values of its own
- An editor of the materials in the settings, with the values for every thickness, operation and tool. The materials that you have are kept,
  each with one row
- A layer of the mill can go through the whole material, whatever its thickness
- The laser can fill shapes with rings along their outline (offset fill), besides parallel lines
- Fixed: after another project was opened, an object of it could be selected because one of the project before was
- Fixed: a plotter whose speed was changed while it was connected got the job at the old pace
- Fixed: saving the settings no longer takes away materials that another computer has added meanwhile
- Fixed: the window does not stand still while a long toolpath is made, so Stop works then too
- Parts are laid out on the smallest area, and no longer in a row across the whole material. The shortest length is still there,
  for a roll
- A computer with a machine is shown by its name in the network, and can be given a name of your own
- A plotter that takes its speed from the program can be told it (off in its settings, as most have it on their panel), and the settings
  explain what the speed is for
- The speed of a job and the power of the laser can be changed while it runs, from 10 to 200 % of what the layers say, and the time that is left
  follows. On a mill the speed of the spindle too, when it follows the program (in its settings)
- The fields for the place and the size of the selection are wider
- Stop is full red only while the machine works or moves; while it stands it is an outline, and works as before
- The probe of a mill can be switched off in its settings, which hides all that belongs to it
- The direction of the mill can be chosen: conventional or climb. Conventional is as before on a mill whose
  y is inverted, as usual; on one whose axes do not turn the drawing over the tool went climb instead, and is now right
- The tabs of the mill are shown on the drawing, and can be added, moved and removed there by hand
- The laser can leave tabs too: places on the outline where it is off, in every pass
- The laser can make up for the width of its beam (kerf), so that parts and holes come out in the size that was drawn. The width
  is a value of the material, and 0 as before until you type it. The strip that the beam burns is shown on the drawing
- The mill can clear the inside corners (dogbones), so that parts with square corners fit together
- Fixed: **Continue** pressed twice after a change of the tool could end the server, or skip a tool
- Fixed: Stop while the pattern of a calibration was being made did not keep it from starting
- Fixed: a pocket of shapes that overlap made the program hang; now it says what is wrong
- Fixed: the window could hang when it was closed while a dialog for a file was open

## 0.6.0, 2026-12-23

The server and the application of 0.5.0 work with those of 0.6.0; projects and settings stay as they are.

- A new window: the layers at the left, the drawing in the middle, the machine at the right. The panel of
  the machine shows only what can be done now, and one big button is always the next step
- The state of the machine, where its head is and Stop are in a bar at the bottom that never goes away, not
  even in the settings and in the calibration
- What is to be done before the start (the origin, the zero of Z, the outline) is a list that ticks itself
- The settings and the calibration have the whole window. The arrows and the origin are in the calibration
- A layer shows the material whose values it has
- Another machine is offered its own port, not the port of the one before it
- The drawing greys the layers that the chosen machine does not cut; before it always went by the laser
- The language that you chose is remembered

## 0.5.0, 2026-12-23

**Update the server and the application together**: one of 0.4.0 does not work with one of 0.5.0.

- Parts are laid out on a sheet or a roll so that little of it is wasted: how many pieces of each, the
  gap, the free edge, and how the parts may turn. Holes and engravings move with their part. It is
  one step of undo, and it says when a sheet is too short
- A library of materials for each machine: the values of a layer are saved under a name and used on
  another layer. It is kept by the server, so it is the same from every computer
- A layer of the mill may have its own feeds, speed of the spindle and depth of a pass, so that one
  tool cuts plywood and aluminium differently
- For a plotter the cross is where its head starts, which may be at the right, the rulers and the place of
  a selection count from there, and a long job in
  panels begins at the head and not at the far end
- The calibration of a plotter no longer shows a dot where the head started, which was in the wrong
  place, and the setting for the direction of the feed says how to find out whether it is needed
- Projects are saved in a new version of the format; older ones still open, and 0.4.0 does not open
  the new ones

## 0.4.0, 2026-12-22

Rezik is now two programs, installed apart: the server at the machine and the application with the
window. **Both have to be installed**, also on one computer.

- `rezik-server` runs without a window, starts with the computer, and is the only one that uses the
  serial port. It is for Linux on a PC, a Raspberry Pi and other ARM boards, and for Windows
- A machine on another computer of the home network can be used, with a key that is entered once. The
  application warns before each start of such a machine, and says when the network fails
- The server stops the machine when it is itself stopped, or when the computer is switched off
- The settings of the machines are kept by the server. The guide says how to move those of 0.3
- Of two open applications only the one that prepared a job can start it

## 0.3.1, 2026-12-22

A CNC mill with GRBL beside the laser and the plotter. The mill was built against one machine (Two
Trees TTC450 Ultra).

- A mill is a machine of its own kind, with homing off, the highest speed of its spindle and a list
  of its tools (flat, ball and V cutters, each with its feeds, its speed and its depth of a pass)
- The tool is moved up and down, and the zero of Z is set by hand on the material or with a probe
- A layer has settings for the mill beside those for the laser and the plotter: cut out outside,
  cut a hole inside, along the line, pocket, drill or engrave, with a tool, a depth, and tabs that
  hold a part that is cut out
- A job of the mill shows its cuts by depth, about how long it takes, and warnings of a cut deeper
  than the material or a layer that cuts nothing
- A job with several tools stops for each change: the new tool gets its zero of Z, and Continue goes
  on
- The calibration guide engraves its pattern on the mill
- Projects are saved in a new version of the format; those of 0.2.0 still open, and 0.2.0 does not
  open the new ones
- **The origin is at the bottom left** for every machine: the head stands at the near-left corner of
  the material, the canvas counts right and up from it, and an imported drawing lies with the
  bottom-left corner of its page on the origin. A project of 0.2.0 keeps its drawings where they
  were, which is now below the origin: move them up before cutting
- A job of the mill says which tool it starts with, and every part of it lifts the tool before the
  spindle starts
- The panel of a mill shows whether the probe touches, so that the probe can be tried without a
  move
- With `REZIK_TRACE` set to a file, all that goes to and from a machine is written to it
- Fixed: a mistake in `rezik.toml` stopped the application. A key that it does not know, such as
  one written by another version, is now ignored; with any other mistake the application starts with
  the default settings, leaves the file alone and shows the mistake.
- Fixed: a machine that reports a fourth axis (`MPos:x,y,z,a`) showed no position; the place from
  the origin is read from the machine (`$#`), which the mill does not repeat in its reports
- 0.3.0 was not published: it started with the origin of the empty canvas at the top left instead of the
  bottom left

## 0.2.0, 2026-12-21

A cutting plotter with HPGL beside the laser. The plotter was checked on one machine (SeikiTech
SK-870T).

- Several machines are set up in the application, each with its own settings, and one of them is
  worked with. The configuration of 0.1.0 is read as one laser
- A plotter with HPGL: cutting with a drag knife and drawing with a pen. The job is sent at the pace
  of the speed of the plotter, which has no flow control, and of the time to lift or lower its tool
- A layer has settings for the plotter beside those for the laser, so one project goes to both
- The way of a drag knife is compensated for the offset of its blade, with an overcut at the end of a
  closed shape
- A weeding frame around a job of the knife, with dividing lines between the shapes
- Long jobs from a roll are cut in panels, and a test shows how well the plotter feeds its material
- The calibration guide works on the plotter
- The size of the test pattern of the calibration can be typed (50 to 2000 mm): a larger pattern
  gives a finer scale
- Projects are saved in a new version of the format; those of 0.1.0 still open, and 0.1.0 does not
  open the new ones

## 0.1.0, 2026-11-28

The first public release. It is for diode lasers with GRBL 1.1 and was checked on one machine
(Grbl_ESP32 1.5C). Windows packages are built and started by CI and were never tried on a real
machine.

- Import of SVG drawings and of PNG and JPEG images, with layers by colour or group
- An editor: select, move, resize and turn with snapping, mirror, align, distribute, basic shapes,
  undo and redo, and projects that are saved to a file
- A layer cuts along its curves, fills its shapes with lines, or engraves its images in dots or in
  shades of grey
- Inner shapes are cut before the ones around them
- Control of the machine: connect, jog, set the origin where the head stands, run the outline of the
  job with the laser dark, start, pause, resume and stop, and an explanation of every alarm
- Settings of the machine in the application, and a calibration guide that finds the directions of
  the axes and the scale from a test cut
- English and Slovak
