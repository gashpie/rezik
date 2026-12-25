# Rezik: the guide

From a new installation to the first cut and the first engraving, on a diode laser with GRBL 1.1,
to the first sticker on [a cutting plotter with HPGL](#a-plotter), and to the first part on
[a CNC mill with GRBL](#a-mill). The names of buttons are the
English ones; the application also speaks Slovak (the gear at the top right, **Language, look and About**).

## The window

- At the **top**: the menu **File**, **Import**, undo and redo, and at the right the machine that is worked
  with (its lamp is green when it is connected) and the gear, which opens the **Settings**. The moon or the sun beside it changes between the light and the dark look;
  until you choose one, Rezik goes by the system.
  After a crash or a power cut the next start offers the work that was not saved; **File** also has the last projects.
- At the **left**: the layers, and under them the settings of the chosen one.
- In the **middle**: the drawing, with the tools beside it and the size and the place of the selection above it.
- At the **right**: the machine. The panel shows what can be done now, and the **big button** at its foot
  is always the next step: Connect, Start, Pause, Resume or Continue. When it cannot be
  pressed, the line above it says what is missing.
- At the **bottom**: the state of the machine, where its head is, and **Stop**. This bar stays in its place in
  the settings and in the calibration too. Stop is full red while the machine works or moves and only an outline while it stands,
  but it works all the time. With a plotter it can be pressed only during a job.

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
- **A mill** throws chips. Wear **eye protection** and keep hands, hair and sleeves away from the
  spindle while it turns; it runs on for a moment after it was stopped. **Clamp the material** so
  that it cannot move or lift, and keep the clamps out of the way of the tool.
- The dust of **fibreglass and of aluminium** harms the lungs: use a vacuum at the tool and wear a
  dust mask. Never mill fibreglass dry with no extraction. Aluminium needs a sharp tool, slow passes
  and attention: chips that weld to the tool break it.
- **Never home the Two Trees TTC450**: its limit switches do not work, and homing drives the axes into
  their ends. Rezik leaves homing off for a mill.

## The server and the application

Rezik is two programs. **rezik-server** runs without a window on the computer that the machine is
plugged into, starts with that computer, and is the only one that uses the serial port. **The
application** is the window in which you draw and from which you run the machine. Both may be on one
computer; then there is nothing to set up between them.

### Installing the server

On Debian, Ubuntu and Raspberry Pi OS (`amd64` for a PC, `arm64` for a 64-bit system on a Raspberry
Pi 3 or newer, `armhf` for a 32-bit one on a Raspberry Pi 2 or newer):

```sh
sudo apt install ./rezik-server_*_arm64.deb
```

On another Linux with systemd unpack `rezik-server-x86_64.tar.gz` (or `aarch64`, `armv7`) and run
`sudo ./install.sh` in its folder; `sudo ./install.sh remove` takes the server away again. On Windows
unpack `rezik-server-windows-x86_64.zip` and run in PowerShell, as administrator, in its folder:

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1
```

A newer version is installed the same way over the older one. **Do it when no job runs:** the server
stops the job, and on Windows the program is ended at once and the machine is not even told to stop.

The server for Windows and the ones for a Raspberry Pi and other ARM boards were tried only by
automated tests, never with a machine. Reports are welcome.

### A machine on another computer

1. On the computer of the machine print the key of the server: `rezik-server key` (on Windows
   `& "$env:ProgramFiles\Rezik server\rezik-server.exe" key`).
2. In the application, in the panel **Connection** at the right, press **Another computer** and enter the address of that
   computer, for example `192.168.1.20`, and the key. It is asked for only once.
3. The computer is shown by the name that the network has for its address, when it has one. **Rename** gives it a name of your own;
   an empty one takes yours away again. The address is in the hint over the name.

**Somebody must stand at the machine.** The application warns you before each start, because from
another room you see neither a fire nor a hand in the way. **When the network fails, the job goes on and Stop does
not reach the machine**; the application says so within a few seconds, and only the switch of the
machine stops it then.

- To allow only Stop, Pause and a lower speed or power from other computers, write `remote_motion = false` at the top of
  `rezik.toml` and restart the server.
- To take the access away from everybody, delete the file `key` and restart the server. It makes a new one.
- **Use it in your home network only.** Nothing is encrypted. Never make the port 7878 reachable from
  the internet.
- If a firewall runs on the computer of the machine, open the TCP port 7878 for the home network. The
  script for Windows does it, for networks that Windows calls private.

### The files of the server

They are in `/var/lib/rezik`, on Windows in `C:\ProgramData\rezik`: `rezik.toml` with the settings of
the machines, and `key`. Restart the server after you have changed them by hand:
`sudo systemctl restart rezik-server`.

Up to version 0.3 the settings were kept by the application. To move them to the server:

```sh
sudo systemctl stop rezik-server
sudo install -o rezik -g rezik -m 644 ~/.config/org.rezik.app/rezik.toml /var/lib/rezik/
sudo systemctl start rezik-server
```

## The rights on the port

On Linux a serial port belongs to a group: `dialout`, or `uucp` on Arch and Manjaro. The packages of
the server put its user `rezik` into that group. If the application still says "You have no right to
use this port", look at the group of the port, the fourth word of `ls -l /dev/ttyUSB0`, and add the
user to it:

```sh
sudo usermod -aG dialout rezik
sudo systemctl restart rezik-server
```

## Connecting the machine

1. Plug the machine in and switch it on. Start Rezik.
2. In the panel **Connection** at the right choose the machine and its port, and press **Connect**. On Linux a USB adapter is listed
   by a long name from `/dev/serial/by-id/`: that name stays the same over restarts, and Rezik
   remembers the port on which a machine answered.
3. If the panel says that nothing answers like a GRBL machine, it is the wrong port or the wrong
   speed of the line: open **Settings** and try another speed (115200 is the usual one).
4. If the state is **Alarm** or **Door**, press **Unlock**.

From then on Rezik connects the machine **on its own** when you start it, when you choose the machine, and when
it is plugged in while Rezik waits for it. It tries once, and only the port on which the machine answered. After you press
Disconnect, or when the machine is lost, connect it yourself.

GRBL starts locked when it is set to home at power-on (`$22=1`). Rezik unlocks such a machine once, right after
it is connected, and says so: **look at the machine before you move it**, because Rezik cannot know whether something
happened before. It never unlocks an alarm that comes later, a machine that may home, or one on another
computer. To switch all of this off, untick **Connect and unlock on its own** in the settings of the machine, for example when
another program uses the same port.

The state **Idle** means that the machine is ready.

## Setting up the machine

The **Settings** (the gear at the top right) hold what is particular to your machine:

- **Full power (S)**: the value of S for the full power, the setting `$30` of GRBL. A wrong value
  burns too weakly or cannot reach the full power.
- **Directions and scale**: set them with the calibration guide below.
- **Speed of jogging**.
- **The machine has limit switches and may home**: leave it off unless the switches work. A
  machine without switches runs into its frame when it homes.

The settings are kept by the server, in [its files](#the-files-of-the-server). It writes them when you
save the settings, and comments added by hand are then lost.

### The calibration guide

A machine may have its axes the other way round than the drawing, and it may move a little more or
less than it is told. Press **Calibrate** in the settings:

1. Type the **long side of the pattern**. The pattern is a rectangle with a letter F, twice as long
   as it is high; 100 mm is the size to start with. The guide says how much free room it needs.
2. Fix scrap on the table and move the head (the arrows are in the guide) to a place with **that much
   free table in every direction**: before the calibration nobody knows which way the machine
   will go. Press **Set origin**, choose a low power, and cut the test pattern.
3. Stand where you stand when you work at the machine and choose the picture that shows the pattern
   as it lies on the table. Measure the long and the short side of the rectangle and type them in.
4. Save, and cut the pattern once more: now it lies as on the screen and measures what was drawn.

A ruler reads to about half a millimetre, which is half a percent of 100 mm. When the directions are
right, run the guide again with **the largest pattern that fits** (up to 2000 mm): the same error of
the ruler then counts a few times less, and the scale is that much finer.

## The first cut

1. **Import** an SVG or a DXF drawing. Its layers (by the groups or the colours of an SVG) are listed in
   the panel **Layers**. A DXF that does not say its unit asks for it and shows how large the drawing would be. Texts, hatches and other things that are
   no lines are left out of a DXF, and Rezik says how many; save the DXF as a text (ASCII) one.
2. Switch a layer on, leave it at "Cut along the curves", and set its power and speed. Start low.
3. Move the head with the arrows to the bottom-left corner of the material (the near left one, as
   you stand at the machine) and press **Set origin**. The cross in the preview is the origin: the
   canvas counts from it to the right and up, and an imported drawing lies with the bottom-left
   corner of its page on it.
4. Press **Outline**: the head runs around the job with the laser dark, so
   that you see where it will be.
5. Press **Start**, which says how long the job takes, and confirm. The panel counts down the time that is left, and at the
   end it says how long the job really took. The big button then pauses the job and resumes it, and **Stop** is in the
   bar at the bottom. A ring on the drawing shows where the head is; for a plotter, which does not say it, it is where the
   head should be by the speed in the settings.
6. While the job runs, **Speed** and **Power** in the panel change all its cuts at once, by 10 % of what the layers say and from
   10 to 200 %: more power or less speed when it does not cut through, the other way when it burns. The power never goes above the full power
   of the laser, so for a layer with 100 % only less speed helps. The time that is left follows. The next job starts at
   100 % again: when a change was right, write it into the layer or the material.

Start is possible only after the origin was set since you connected: the machine remembers an old
origin, which may be anywhere. The steps under **Before the start** are ticked as they are done, and the
line above the big button says what is still missing. The job is made of the drawing when you press Start or Outline, so it is always
what you see; with a large drawing it takes a moment.

Inner shapes are cut before the ones around them, so that a part is cut while the sheet still holds it.

### Only a part of the drawing, and where it starts

Two choices under **Job** in the panel of the machine are the same for a laser, a mill and a plotter:

- **Only the selected objects**: of the selected objects those are cut whose layer is on. The others are grey on the
  drawing, and the panel says how many of them are in the job. The choice stays on after the job, so that you can select the next part and start
  again. It goes off when you open another project.
  Each is cut as in the job of the whole drawing: a hole alone is cut on the inside of its line, and a pocket leaves its
  islands standing even when only its outline is selected.
- **At the origin of the machine lies** *the origin of the drawing*: everything is cut in its place in the drawing, so one part can be
  cut again where it was in the whole sheet. Or *the corner of what is cut*: the part is cut from the origin that you
  have set, which is good for a leftover of the material. The bottom-left corner counts, on a plotter the corner that it counts from,
  and with the weeding frame that of the frame. A mill and a lead-in of the laser reach a little past the corner, so leave them room.

The cross on the drawing shows the place that lies at the origin of the machine, and the question before the start says both choices. Run
the **Outline** first. When a print is cut around, its marks say where the job lies, and only the first choice is there.

## Materials

Above the layers choose the **Material** and its **Thickness**, once for the whole job. A layer says only what is
done with it (and, on a mill, with which tool); the power, the speed, the passes and the like come from
the material. Another material or thickness changes them in all the layers at once, and one **Undo** takes it back.

To start a library, choose **Add a material…** and give it a name, such as "Plywood". Type the values of a layer that
you have tried, and press **Save into the material**.

- **A layer whose values are missing** is red and nothing starts until it has them: type them, or start with
  the values for the nearest thickness and try them on a scrap.
- **Change only for this layer** gives a layer its own values. It is marked **own**, and another material leaves it
  as it is. Save its values into the material, or go back to those of the material.
- **The laser** has values of a cut for every thickness; a row with no thickness is for all that have none of their
  own. A fill and an engraving are for all thicknesses. **The mill** has values for every tool, and the thickness is the depth of
  the layers that go **Through the whole material**. **The plotter** has the passes; the force and the speed are
  set on its panel, so write them into the note.
- **Test a material** (a laser) finds the values: squares with the power growing to the right and the speed growing up, with their numbers engraved
  beside them. Set the origin at the bottom left of a scrap, cut the test, click the best square, and its values are in the material. **Width of the cut**
  cuts a square that you measure, and saves the kerf. The open drawing is not touched.
- **Edit the materials** opens the library in the **Settings**: names, notes, all the values, a copy and removal. The
  changes are kept with **Save**, and the layers that have their values from the material take them.
- The library belongs to the machine and is kept by its server, so it is the same from every
  computer. It starts empty: values from another machine would be a guess.
- A project keeps the values that it was made with. When the material has others by the time you open it, Rezik says so
  and changes nothing until you press **Take the values of the material**.

Without a material every layer has the values that you type into it.

A library of version 0.6 or older is kept: each of its materials has one row now. Put rows of the same material together
and give the cuts their thickness in **Edit the materials**.

## Texts

Press **T** beside the drawing, click where the text begins, and write it at the left: more lines too. The **height** is that of a capital letter.
**Letters apart** adds space between the letters, or takes it away when it is less than 0; letters that touch are joined, so that no cut goes through
them. With the alignment to the centre or to the right the place of the click is the middle or the end of the lines.

A double click on a text, or **T** in the bar above the drawing, changes it. The project keeps the curves of the letters too, so it is cut the same on a
computer that does not have the font; only to change the text there you have to choose another one. Tabs placed by hand are gone after a change.

## Laying parts out

For a simple grid of the same part select it and press **Grid of copies** in the bar above the drawing: columns, rows and the gap
between them. The copies go from the origin onto the material.

**Lay out on the material**, the last of the tools beside the drawing, puts the parts close to each other, from the origin to
the right and up.

1. Select the parts, or nothing for the whole drawing. The outline of a part is enough: what lies wholly inside it goes with
   it, on any layer. What only crosses the outline has to be selected too. An imported drawing may lie over one that is there
   already: move it aside first, or what is under it goes along. The rest stays where it is, also when
   the layout comes to lie over it.
2. Type the size of the material. It is drawn on the canvas. A size left empty is a roll.
3. Set the **free edge**, the **gap between parts** and the **pieces of each part**. For a mill the gap
   has to be at least the width of the tool that cuts the parts out, or it would cut into the
   neighbour.
4. Say how the parts **may turn**: by 180° keeps the grain of plywood, not at all keeps the
   direction of a pattern.
5. Say what to **look for**: the smallest area is a compact block that leaves the rest of a sheet for later, the shortest
   length fills the width of a roll. A plotter starts with the second, the other machines with the first.
6. Press **Lay out**. It looks for a better layout for the time that you give it, 10 s at first; more time
   helps with many parts. You can work meanwhile, but a change of the drawing throws the layout away.

A part is a closed shape with everything that lies in it or crosses it, on any layer: its holes and
its engraving move with it. A text without an outline around it would be laid out letter by letter:
tick **Keep everything together as one part**. No part is laid into the hole of another one.

When the parts do not fit on the sheet, nothing is moved, and Rezik says how long the sheet would have
to be.

For a plotter the material is drawn from the corner where its head starts, which may be the right one, and in
the direction of the feed. Both come from its calibration and its settings. The rulers and the fields **X**
and **Y** count from that corner onto the material: 0 and 0 is the part in the corner.

## Tabs of a laser

A part that is cut through can fall or tip up into the way of the head. A layer that cuts can leave **tabs**: places
on its closed shapes where the laser is off in every pass, so that the material stays whole there. Unless the layer has the **Kerf** (see below), the beam
takes a little from both sides, so try the width on an offcut; 0.5 mm is a start. They are placed and edited on the drawing
as those of the mill (see **Tabs** there). Tabs that you placed by hand belong to the shape, so the laser and the mill
both keep them; the number and the width are set for each.

## The size of the parts (kerf)

The beam burns away a strip of the material, so a part comes out a little smaller than it was drawn and a hole a little
larger. Type the width of the strip as the **Kerf** of a layer that cuts, and the beam goes half of it beside the closed shapes.
Open lines are cut as they are, and so is a hole that is smaller than the beam.

1. Cut a square of 50 mm with the kerf 0 and measure it. What is missing to 50 mm is the kerf: 49.8 mm means 0.2.
2. Type it into the layer and press **Save into the material**: it depends on the material, its thickness, the power and
   the speed.
3. **The beam goes** *around parts*: the outer shapes are parts, the shapes in them are holes. Choose *in holes* for a layer that
   has only holes, for example when they are cut before the outline on another layer: a shape is looked at only among those of its
   own layer.

The strip that the beam burns is drawn over the shapes, in orange, as wide as it is and with gaps at the tabs. Zoom in to see on which side of a
line it goes. It is there only while the layer is on and has a kerf.

For a press fit type a little more than was measured, for a loose one a little less.

## A lead-in and the air

Where a cut begins, the beam leaves a small mark. With a **Lead-in** of a millimetre or two the cut begins beside the shape, in the
waste, and comes to its line from there. The orange line on the drawing shows it. Where another part is too near, or a hole is too small, the cut
begins on its line as without it. A shape is a part or a hole as for the kerf.

**Air during this layer** switches the output for the air of the controller (`M8`) on and off (`M9`), for a pump or a valve that is
connected to it. It is off after the job, after Stop and after an error.

## Engraving and filling

- **An image** (PNG or JPEG) comes on a layer of its own that engraves. "Dots (dithering)" gives
  even shades on most materials; "Shades as power" needs a material that answers to the power evenly.
  10 lines per mm is a good start.
- **A drawing** is filled when its layer is set to "Fill the shapes": closed shapes are filled with
  lines at the gap and the angle that you choose, and holes stay empty. A gap of 0.2 mm gives an
  even fill with most diodes. The pattern "Along the outline (offset)" fills with rings instead, from the middle
  out to the edge, as a pocket on the mill: the edge comes out smooth and there are no ends of lines on it.

## A plotter

A cutting plotter with HPGL over a serial line is a machine of another kind. It never answers, so
Rezik cannot know what it does: **the origin is set and the head is moved on the panel of the
plotter**, and so are the speed and the force of the knife.

### Setting it up

1. Open **Settings** and press **Add a machine**, **Plotter (HPGL)**. The new machine is the one that is
   worked with; the panel **Connection** and the menu at the top right change between the machines while
   none is connected.
2. Choose the port and the speed of the line (9600 is the usual one).
3. **Speed on the panel**: it does not change the speed of the plotter, type the speed that is set on the panel of the plotter, in mm/s (1 inch
   per second is 25.4 mm/s). The plotter has no way to say that it is busy, so the job is sent at
   this pace. **If the number here is higher than the speed on the panel, the cut is ruined.** A
   lower number only makes the job slower. **Time to lift or lower the tool** is counted into the
   pace too (80 ms to start with): if the plotter goes on drawing for seconds after a pause or the
   end of a job of many short lines, raise it; if it stands still between short lines, lower it.
   With too little time the plotter holds many commands, and it then cuts corners round.
   **The plotter takes its speed from the program**: some plotters know the command `VS` of HPGL. With this on, Rezik sets the speed
   before every job. Try it with a pen and two very different speeds; if the plotter moves the same, leave it off.
4. Connect, load a piece of material, and run **Calibrate**: it works as for the laser, with the
   origin set on the panel. A plotter starts every job in its corner, so only the way the letter F
   lies counts.

### Cutting and drawing

A layer has settings for the plotter beside those for the laser, and is switched on for each on its
own. With a plotter chosen, the panel **Layers** shows the tool in place of the power:

- **Knife**: cuts along the curves, inner shapes first.
- **Pen**: draws the curves, and fills the closed shapes with lines if you tick it.

Set the origin on the panel of the plotter, press **Outline** (the head runs around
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


### A weeding frame

In the panel **Job**, **Weeding frame** cuts a rectangle around the shapes, after them, at the margin
that you choose. **Dividing lines** adds straight cuts across the frame wherever one crosses no
shape, so that the waste comes off in pieces.

### Cutting around a print

For stickers and other pictures that are printed first and then cut out. The plotter has no camera, so you show it four marks on the printed sheet.

1. Draw what is to be cut and switch its layer on for the plotter. Layers that are off are the picture: they are printed, closed shapes filled
   with the colour of the layer. In the panel **Job** switch on **Cut around a print**. Marks appear around the drawing at the margin that
   you choose; one of them has a circle.
2. **Save the sheet for the printer** writes an SVG file with the marks and the picture. You can add a colour picture to it in a program such as Inkscape,
   where the cut is there as a hidden layer to fit it to. Do not move the marks. Print it **at 100 %**, not fitted to the page.
3. Put the sheet into the plotter so that the mark with the circle is at the origin of the plotter. A sheet that lies a little crooked is all right. Set the origin on the panel over
   that mark, or better a few mm before it: the head cannot go before the origin, and with a crooked sheet another mark can lie there.
4. **Go to the mark** moves the raised head. Move it with the arrows until the tip is exactly over the middle of the mark, at last by
   steps of 0.1 mm, and press **The tip is over the mark**. The head goes to the next one by itself. After the fourth Rezik says how well they fit: up to 0.2 mm is
   good, and with more it is worth finding them again.
5. **Outline** and **Start** work as always. The job is turned, stretched and skewed as the sheet is.

After the job the marks are forgotten, because the next sheet lies elsewhere. A change of the drawing that moves the marks needs a new print.

### Long jobs from a roll

Over a long job the rollers let the material slip a little every time it is fed far back and forth.

- **Length of a panel** in Settings does a long job panel by panel: everything that begins in the
  first stretch of the material, then the next stretch. 300 to 500 mm is a start. 0 does the job as
  a whole.
- **Test the feed** in the calibration guide, with a pen: the plotter draws a mark, feeds the
  material by the length and back three times, and draws a mark after each run. The marks at the
  start should lie in one line; how far the last one is off is the slip after three runs. If the
  test runs the head across instead of feeding the material, change the tick at **The feed test moves
  the head and not the material** in Settings.

### What Rezik cannot notice

A plotter that is switched off, or whose cable is pulled out behind the USB adapter, looks the same
as one that works: the job is sent to its end. Only a USB adapter that is pulled out is noticed.

## A mill

A CNC mill with GRBL 1.1 is a machine of the third kind. It was built against the Two Trees TTC450
Ultra (`docs/machines/mill.md`). The top of the material is the zero of Z: a depth is how far below
it the tool goes.

### Setting it up

1. Open **Settings** and press **Add a machine**, **Mill (GRBL)**. Homing is off; leave it off on the TTC450.
2. Choose the port. **Highest speed of the spindle (S)** is the `$30` of the machine (10000 on the
   TTC450).
3. **Tools**: every cutter that you use, with its number, its shape (flat, ball or V with its
   angle), its diameter, the feed along the material and when it goes down (plunge), the speed of
   the spindle and how deep one pass goes. A new mill has one flat cutter of 3.175 mm. Start with
   the values of the maker of the cutter and with shallow passes.
4. **The speed of the spindle can be changed during a job**: tick it when the speed follows the program. On the TTC450 a knob on the
   box sets it, so leave it off. The speed of the movement can be changed during a job on every mill.
5. **The mill has a probe for the zero of Z**: untick it if it has none or the probe does not work. All that belongs to
   the probe is then hidden. Otherwise measure the **thickness of the probe plate** (see below).
6. Connect. The TTC450 starts locked, and Rezik unlocks it.
7. Run **Calibrate**: the test pattern is only engraved, a few tenths of a millimetre deep, with a
   tool that you choose. Clamp a flat piece of scrap, set the origin and the zero of Z on it first.

### The zero of Z

Every job needs the zero of Z on the top of the material, set after the machine was connected and
again after every change of the tool.

- **By hand with paper**: put a sheet of paper on the material, move the tool down with the arrow
  of **Z** (choose a small step near the material) until it just drags the paper, and press **Set Z zero**.
  The paper is about 0.1 mm: that much shallower are the cuts.
- **With the probe**: lay the plate on the material under the tool, clip the wire to the tool, and
  press **Probe Z**. The tool goes down slowly, at most 25 mm, until it touches the plate; the zero
  is then the thickness of the plate lower. If it touches nothing the machine stops in an alarm and
  the zero is not set: unlock, check the clip and the plate, and try again. **Before the first
  probe**, with the clip on the tool, touch the plate to the tool by hand: next to **Probe Z** the
  panel must change from "The probe does not touch." to "The probe touches.". If it does not, the
  machine does not feel the plate and will push the tool into it: do not probe, check the wires.

### Milling

With a mill chosen, the panel **Layers** shows, for every layer:

- **Operation**: **Cut out (outside)** goes round a shape outside it, so the part keeps its size;
  **Cut a hole (inside)** goes inside it; **Along the line** follows the line with the middle of the
  tool; **Pocket** clears the inside of the closed shapes; **Drill** makes a hole at the middle of
  every shape, lifting the tool to clear the chips; **Engrave** follows the lines, for text and
  marks; **Carve with a V bit** makes signs, see below.
- **Tool** of the settings, and the **depth**, or **Through the whole material**. A deep cut is made in passes.
- How the tool cuts, from the [material](#materials). With no material chosen it cuts as the tool is set in the settings, or by
  **Own cutting values**.
- **Direction** for **Cut out**, **Cut a hole** and **Pocket**. **Conventional** pushes the tool away from the material and
  suits a light machine with play in its axes; a new layer has it. **Climb** pulls the tool into the material: the edge is
  often cleaner and the tool stays sharp longer, but a machine with play can jerk, so try it with a shallow pass. It
  follows the axes in the settings of the mill, so those have to be right (see the calibration).
- **Clear the inside corners (dogbones)** for joints: a round tool leaves inside corners round, and a part with
  square corners does not fit in. With this the tool goes into every inside corner until its edge is at the corner, which
  leaves a small round notch there. It is for **Cut out**, **Cut a hole** and **Pocket**. Corners sharper than 45° and those that
  the tool does not fit into stay as they are.
- **Ramp**: the tool goes down along its way at this angle instead of straight, which most cutters like better: 3 to 5 degrees for wood and
  plastic, 2 for aluminium. In a pocket it goes down round and round. Where there is no room, as in a hole hardly wider than the tool, it goes straight down and
  Rezik says so. 0 is straight down.
- **Finishing** leaves this much (0.1 to 0.3 mm) at the walls and takes it by one last pass at the full depth, so the walls are smooth and
  the size is truer. It is for **Cut out**, **Cut a hole** and **Pocket**. With **Cut out** through the material hold the part with tabs.
- **Tabs** for a part that is cut out: bridges that hold it in the material until the end, so that
  it does not fly away. Cut them by hand afterwards. The number places them evenly on every closed shape; the dots on
  the drawing show where. **Edit the tabs**, or the tool **Place the tabs** beside the drawing, changes them: click an
  outline to add a tab, drag a tab to move it, click it to remove it. The shape that you changed then keeps its tabs as
  they are, also when it is moved or turned, and the number is for the others. **Place them again** goes back to
  the even ones.

**Carve with a V bit** cuts the inside of closed shapes, such as the letters of a [text](#texts), with a tool of the shape V. The bit goes as deep as the
shape is wide there: shallow in thin strokes, deep in wide ones, and up to the surface in every corner, so the edges are as they are drawn and the
corners sharp. The depth is the greatest one, and it is never deeper than the bit is wide. A shape that is wider than the bit reaches there has a flat floor, which the
point of the bit cuts in lines very close to each other; for large floors that takes long, so clear most of them with a **Pocket** of a
flat tool in another layer first. The angle of the bit in the settings and the zero of Z have to be right: with 0.1 mm too deep a
60° bit makes every stroke 0.12 mm wider. The shapes of a layer that is carved, or cut as a pocket, must not overlap: join them in the drawing, or put
them on layers of their own.

Order the layers as they are to be milled: engravings and pockets first, holes, and the outline last.

In the panel **Job** type the **safe height** at which the tool moves over the material. The cuts are shown on the
drawing as you change it, faint where they are shallow and strong where they are deep, red where they go below the
material, and about how long the job takes. A warning names the layers that go deeper than the
material, and those that cut nothing because the tool is too wide for their shapes.

Set the origin and the zero of Z, press **Outline** (the tool runs around the job at the safe height
with the spindle off), then **Start**. The spindle starts and waits a moment before the first move.

### A change of the tool

A job whose layers use several tools stops after the last cut of a tool. The tool is up and the
spindle off, and the panel at the right says which tool to put in.

1. Change the tool. The spindle must stand still; switch the machine off for it if you can.
2. Set the zero of Z again, by paper or with the probe: the new tool is not as long as the old one.
3. Press **Continue**. **Stop** ends the job here instead.

## Going on with a job that was broken off

After Stop, an alarm, a cable that was pulled out or a power cut the panel at the right offers to **go on with the broken-off
job**, also when Rezik was closed in the meantime. Do not move the material.

1. The blue cross on the drawing shows from where. It is a little before the place where the job ended (1 mm on the laser, 5 mm on
   the mill), so that nothing is left out. To choose another place, move the slider, or press **Choose on the drawing** and click the
   line. **Where it ended** takes you back. The job that goes on is the one that ran: a change of the drawing since then is not in it,
   and if the drawing was moved, the cross does not lie on it.
2. Make sure that the origin is where it was. After Stop it is. After the machine was switched off it is not, unless the
   machine has found its place again by homing: move the head to the same corner as before and press **Set origin**.
   On the mill the same goes for the zero of Z.
3. Tick that the material and the origin are where they were and press **Go on**.

The mill goes up to the safe height first, starts the spindle, moves over the place and goes down slowly. When the chosen place needs
another tool than the one that was in, put it in and set its zero of Z first.

**A plotter does not say where it is**, so you always choose the place: look where the cut ends, choose it on the drawing, and check that the
origin on the panel is the same.

Starting another job, or **Forget it**, ends the offer.

## When something goes wrong

| What you see | What to do |
| --- | --- |
| The window stays empty (Linux, NVIDIA card) | Rezik switches the DMA-BUF renderer of WebKitGTK off on its own for NVIDIA. If the window is still empty, start it with `WEBKIT_DISABLE_DMABUF_RENDERER=1`. |
| "No server answers on this computer" | Install the server, or look at why it does not run: `systemctl status rezik-server`. |
| "The server does not answer" | Check the address, that the computer is on, and its firewall (the TCP port 7878). |
| "The connection to the server is lost" | The job goes on. Use the switch of the machine if you must stop it. The application connects again by itself. |
| "There is no such port" | The machine is not plugged in or not switched on. Press **Refresh**. |
| "You have no right to use this port" | See [The rights on the port](#the-rights-on-the-port). |
| "Another program uses this port" | Close the other sender (LaserGRBL, LightBurn, a serial monitor). |
| "The line to the machine broke" | The cable was pulled out or the machine was switched off. Connect again and set the origin again. |
| The plotter cuts garbage or stops in the middle | The speed in Settings is higher than the speed on the panel of the plotter: see [A plotter](#a-plotter). |
| The plotter does nothing | It says nothing either. Check that it is switched on and online, the port and the speed of the line (9600). |
| An alarm with a number | The panel explains it. Press **Unlock**; after an alarm the machine may have lost its position, so set the origin again. |
| The drawing is cut mirrored, upside down or at a wrong size | Run the calibration guide. |
| Start says "Set the zero of Z to start" | The zero belongs to one connection and one tool: see [The zero of Z](#the-zero-of-z). |
| The probe ends in alarm 5 | It touched nothing: unlock, check the clip on the tool and the plate under it, and probe again. |
| The mill cuts too shallow or into the board under the material | The zero of Z is off: set it again on the top of the material, after every change of the tool. |
| The spindle does not change its speed | Some mills set the speed with a knob on the control box, and the speed typed in Rezik does nothing there: turn the knob before the start. |
| A layer of the mill "cuts nothing" | The tool is wider than its shapes: choose a narrower one. |

When you report a problem, say what the application showed, which machine and firmware you have
(the panel shows the version after it connected), and your system. What the server says is in
`journalctl -u rezik-server`. To record all that the server and a machine say to each other, run
`sudo systemctl edit rezik-server`, add these two lines, restart the server, and send the file:

```ini
[Service]
Environment=REZIK_TRACE=/var/lib/rezik/trace.txt
```
