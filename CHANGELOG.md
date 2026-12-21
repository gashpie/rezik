# Changelog

What changed for the people who use Rezik, newest first.

## 0.2.0, not released yet

A cutting plotter with HPGL beside the laser. The plotter was checked on one machine (SeikiTech
SK-870T).

- Several machines are set up in the application, each with its own settings, and one of them is
  worked with. The configuration of 0.1.0 is read as one laser
- A plotter with HPGL: cutting with a drag knife and drawing with a pen. The job is sent at the pace
  of the speed of the plotter, which has no flow control, and of the time to lift or lower its tool
- A layer has settings for the plotter beside those for the laser, so one project goes to both
- The way of a drag knife is compensated for the offset of its blade, with an overcut at the end of a
  closed shape
- The play of the axes of a plotter is taken up, and a test with a pen finds it with no measuring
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
