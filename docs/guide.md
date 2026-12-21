# Rezik: the guide

From a new installation to the first cut and the first engraving, on a diode laser with GRBL 1.1,
and to the first sticker on [a cutting plotter with HPGL](#a-plotter). The names of buttons are the
English ones; the application also speaks Slovak (the buttons EN and SK at the top right).

## Safety

- Wear **eye protection for the wavelength of your laser**, and so does everybody near the machine,
  from the first step to the last.
- Burn only material that you know. Fix it to the table. Keep water or an extinguisher at hand and
  **never leave a running laser alone**: an engraving takes minutes and wood can catch fire.
- Know where the **power switch of the machine** is and keep a hand near it. Stop in the application
  is a soft stop over the USB line. It is **not an emergency stop**.
- A job starts from the **origin** that you set, and the head **moves there on its own** when you
  press Start or Outline. Keep its way free.
- An engraving runs the head past both sides of the image (the overscan, 2.5 mm unless you change
  it) with the laser dark. The table must be free there too.
- Start with a low power and raise it on scrap.
- **A plotter** moves its head and its material as soon as a job starts, and it cannot be stopped at
  once from the application (see [A plotter](#a-plotter)). Keep hands, hair and sleeves away from
  the head and the rollers, and know where its power switch is.

## The rights on the port

On Linux a serial port belongs to a group, and a user outside of that group may not open it. The
application then says "You have no right to use this port."

```sh
ls -l /dev/ttyUSB0          # the group is the fourth word: dialout, or uucp on Arch and Manjaro
sudo usermod -aG dialout "$USER"     # or uucp
```

Log out and in again for the group to count.

## Connecting the machine

1. Plug the machine in and switch it on. Start Rezik.
2. In the panel **Machine** choose the port and press **Connect**. On Linux a USB adapter is listed
   by a long name from `/dev/serial/by-id/`: that name stays the same over restarts, and Rezik
   remembers the port on which a machine answered.
3. If the panel says that nothing answers like a GRBL machine, it is the wrong port or the wrong
   speed of the line: open **Settings** and try another speed (115200 is the usual one).
4. If the state is **Alarm** or **Door**, press **Unlock**. GRBL starts locked when it is set to
   home at power-on.

The state **Idle** means that the machine is ready.

## Setting up the machine

**Settings** in the panel of the machine holds what is particular to your machine:

- **Full power (S)**: the value of S for the full power, the setting `$30` of GRBL. A wrong value
  burns too weakly or cannot reach the full power.
- **Directions** and **Size**: set them with the calibration guide below.
- **Speed of jogging**.
- **The machine has limit switches and may home**: leave it off unless the switches work. A
  machine without switches runs into its frame when it homes.

The settings are kept in the file `rezik.toml` in the configuration folder of the application
(`~/.config/org.rezik.app/` on Linux). The application writes that file, so comments added by hand
are lost when you save the settings.

### The calibration guide

A machine may have its axes the other way round than the drawing, and it may move a little more or
less than it is told. Press **Calibrate**:

1. Type the **long side of the pattern**. The pattern is a rectangle with a letter F, twice as long
   as it is high; 100 mm is the size to start with. The guide says how much free room it needs.
2. Fix scrap on the table and move the head (the arrows in the panel) to a place with **that much
   free table in every direction**: before the calibration nobody knows which way the machine
   will go. Press **Set origin**, choose a low power, and cut the test pattern.
3. Stand where you stand when you work at the machine and choose the picture that shows the pattern
   as it lies on the table. Measure the long and the short side of the rectangle and type them in.
4. Save, and cut the pattern once more: now it lies as on the screen and measures what was drawn.

A ruler reads to about half a millimetre, which is half a percent of 100 mm. When the directions are
right, run the guide again with **the largest pattern that fits** (up to 2000 mm): the same error of
the ruler then counts a few times less, and the scale is that much finer.

## The first cut

1. **Import** an SVG drawing. Its layers (by the groups or the colours of the drawing) are listed in
   the panel **Layers**.
2. Switch a layer on, leave it at "Cut along the curves", and set its power and speed. Start low.
3. Move the head with the arrows to where the top-left corner of the drawing should be and press
   **Set origin**. The cross in the preview is the origin.
4. Press **Prepare job**, then **Outline**: the head runs around the job with the laser dark, so
   that you see where it will be.
5. Press **Start** and confirm. **Pause**, **Resume** and **Stop** are in the panel **Job**.

Start is possible only after the origin was set since you connected: the machine remembers an old
origin, which may be anywhere. Under the buttons the application says what a prepared job still
waits for.

Inner shapes are cut before the ones around them, so that a part is cut while the sheet still holds it.

## Engraving and filling

- **An image** (PNG or JPEG) comes on a layer of its own that engraves. "Dots (dithering)" gives
  even shades on most materials; "Shades as power" needs a material that answers to the power evenly.
  10 lines per mm is a good start.
- **A drawing** is filled when its layer is set to "Fill the shapes": closed shapes are filled with
  lines at the gap and the angle that you choose, and holes stay empty. A gap of 0.2 mm gives an
  even fill with most diodes.

## A plotter

A cutting plotter with HPGL over a serial line is a machine of another kind. It never answers, so
Rezik cannot know what it does: **the origin is set and the head is moved on the panel of the
plotter**, and so are the speed and the force of the knife.

### Setting it up

1. Open **Settings** and press **Add: Plotter (HPGL)**. The new machine is the one that is worked
   with; the list at the top of the panel **Machine** changes between the machines while none is
   connected.
2. Choose the port and the speed of the line (9600 is the usual one).
3. **Speed of the head**: type the speed that is set on the panel of the plotter, in mm/s (1 inch
   per second is 25.4 mm/s). The plotter has no way to say that it is busy, so the job is sent at
   this pace. **If the number here is higher than the speed on the panel, the cut is ruined.** A
   lower number only makes the job slower. **Time to lift or lower the tool** is counted into the
   pace too (80 ms to start with): if the plotter goes on drawing for seconds after a pause or the
   end of a job of many short lines, raise it; if it stands still between short lines, lower it.
4. Connect, load a piece of material, and run **Calibrate**: it works as for the laser, with the
   origin set on the panel. A plotter starts every job in its corner, so only the way the letter F
   lies counts.

### Cutting and drawing

A layer has settings for the plotter beside those for the laser, and is switched on for each on its
own. With a plotter chosen, the panel **Layers** shows the tool in place of the power:

- **Knife**: cuts along the curves, inner shapes first.
- **Pen**: draws the curves, and fills the closed shapes with lines if you tick it.

Set the origin on the panel of the plotter, press **Prepare job**, **Outline** (the head runs around
the job with the tool up) and **Start**. **Stop and Pause only end the sending**: the plotter still
carries out the moves that it has already got, a few at most when the time of the tool is right. For an emergency use the switch of the
plotter.

### The blade

The tip of a drag knife is a little behind the axis of its holder, usually 0.25 to 0.5 mm, so a
knife that is led along the drawing cuts corners round. In **Settings**:

- **Offset of the knife**: with the right offset the corners are sharp. Cut a square of 10 mm on
  scrap: if its corners are round, raise the offset; if they have little hooks, lower it. 0 cuts
  with no compensation.
- **Overcut**: a closed shape is cut this far past its start, so that it comes out of the foil.
  0.5 mm is a usual value.

If two opposite corners of the square stay round whatever the offset, an axis of the plotter has
play: when it turns back, it stands still for a moment. **Test the play** in the calibration guide,
with a pen, draws a row of pairs of upright lines and a column of pairs of lying lines. The lines of a
pair are reached from opposite sides, each pair with 0.05 mm more taken up than the one before, and
the first line of each row is the longest. Look at them with a magnifier, type the number of the pair
that is one straight line in each, counted from the longest line, and save: the play is taken up in
every job from then on.

### A weeding frame

In the panel **Job**, **Weeding frame** cuts a rectangle around the shapes, after them, at the margin
that you choose. **Dividing lines** adds straight cuts across the frame wherever one crosses no
shape, so that the waste comes off in pieces.

### Long jobs from a roll

Over a long job the rollers let the material slip a little every time it is fed far back and forth.

- **Length of a panel** in Settings does a long job panel by panel: everything that begins in the
  first stretch of the material, then the next stretch. 300 to 500 mm is a start. 0 does the job as
  a whole.
- **Test the feed** in the calibration guide, with a pen: the plotter draws a mark, feeds the
  material by the length and back three times, and draws a mark after each run. The marks at the
  start should lie in one line; how far the last one is off is the slip after three runs. If the
  test runs the head across instead of feeding the material, tick **The material is fed along the y
  axis of the machine** in Settings.

### What Rezik cannot notice

A plotter that is switched off, or whose cable is pulled out behind the USB adapter, looks the same
as one that works: the job is sent to its end. Only a USB adapter that is pulled out is noticed.

## When something goes wrong

| What you see | What to do |
| --- | --- |
| The window stays empty (Linux, NVIDIA card) | Rezik switches the DMA-BUF renderer of WebKitGTK off on its own for NVIDIA. If the window is still empty, start it with `WEBKIT_DISABLE_DMABUF_RENDERER=1`. |
| "There is no such port" | The machine is not plugged in or not switched on. Press **Refresh**. |
| "You have no right to use this port" | See [The rights on the port](#the-rights-on-the-port). |
| "Another program uses this port" | Close the other sender (LaserGRBL, LightBurn, a serial monitor). |
| "The line to the machine broke" | The cable was pulled out or the machine was switched off. Connect again and set the origin again. |
| The plotter cuts garbage or stops in the middle | The speed in Settings is higher than the speed on the panel of the plotter: see [A plotter](#a-plotter). |
| The plotter does nothing | It says nothing either. Check that it is switched on and online, the port and the speed of the line (9600). |
| An alarm with a number | The panel explains it. Press **Unlock**; after an alarm the machine may have lost its position, so set the origin again. |
| The drawing is cut mirrored, upside down or at a wrong size | Run the calibration guide. |

When you report a problem, say what the application showed, which machine and firmware you have
(the panel shows the version after it connected), and your system.
