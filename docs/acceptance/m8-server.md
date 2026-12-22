# Milestone 8: the maintainer's check

The server and the application apart, on the real machines. Write what you saw into the tables. A hand
stays near the switch of the machine all the time, and somebody stands at it whenever a job is started from another
computer. Use scrap, or a pen in the plotter.

## 1. The move from 0.3, the computer of the laser

**Do** Close Rezik 0.3. Install the package of the server, move `rezik.toml` as
[the guide](../guide.md#the-files-of-the-server) says, and start the application 0.4.0 there.
**Expect** No yellow bar. The laser and the plotter are in the list with their settings, and connect.

| Record | |
| --- | --- |
| The system and the package | Manjaro, `rezik-server-x86_64.tar.gz` and the AppImage (build of 4bea472) |
| The machines and their settings are there | Yes, the laser and the plotter; no yellow bar |
| The laser connects, a small job runs | Yes, the whole job (100 × 50 mm rectangle) |

## 2. The same on the computer of the mill

| Record | |
| --- | --- |
| The system and the package | Manjaro, `rezik-server-x86_64.tar.gz` and the AppImage (193ed4d) |
| The mill, its settings and its tools are there | Yes; no yellow bar |
| The mill connects and jogs | Yes |

## 3. The laser from the workstation

**Do** On the workstation press **Another computer…**, enter the address and first a wrong key, then the
right one.
**Expect** The wrong key is refused with an explanation. With the right one the machine is there, and the panel says
that it is on another computer and on which.

**Do** With somebody at the laser, prepare a small job, press **Outline**, then **Start**.
**Expect** Start asks with a warning first. The job runs as from its own computer.

| Record | |
| --- | --- |
| The wrong key | Refused with an explanation, but the computer stayed in the list and nothing showed how to correct the key. Repaired: the form opens again with the address and asks for the right key (193ed4d, tried again: yes) |
| The sign and the warning | Start asked with the warning first |
| The job, its size | The whole job ran; the size was not reported |

## 4. Pause and Stop from the workstation

**Do** Start again, press **Pause**, **Resume** (it asks), then **Stop**.
**Expect** Pause and Stop act at once and never ask.

| Record | |
| --- | --- |
| Pause, Resume | Paused at once without asking; Resume asked with the warning |
| Stop, how fast | At once, without asking |

## 5. The network fails during a job

**Do** Start a job of a minute or more and pull the network cable of the workstation (or switch its Wi-Fi off).
**Expect** Within about four seconds the window says that the connection is lost and that Stop does not reach the machine.
The job goes on to its end. With the cable back the application connects by itself.

| Record | |
| --- | --- |
| After how long it said so | Within a few seconds |
| The job went on | Yes, to its end |
| It connected again | Yes, by itself |

## 6. The mill from the workstation

**Do** With the tool in the air (zero of Z 20 mm above the material) start a job with two tools, and
**Continue** after the change of the tool.
**Expect** Start and Continue ask with the warning.

| Record | |
| --- | --- |
| The job, the change of the tool | Start and Continue asked with the warning; the job went on after the change to its end |

## 7. The server is stopped during a job

**Do** With the tool of the mill still in the air, start the job and run
`sudo systemctl stop rezik-server` on its computer. Then start the server again.
**Expect** The mill stops **and its spindle too**.

| Record | |
| --- | --- |
| The movement and the spindle | The mill stopped and the spindle went off |

## 8. A restart of the computer

**Do** Restart the computer of a machine and do not start anything on it.
**Expect** The application on the workstation connects to it by itself.

| Record | |
| --- | --- |
| It connected | Yes, by itself (the computer of the mill) |

## 9. The server on a Raspberry Pi

**Do** Install the `.deb` for its system, plug a machine into it, and run a small job from the workstation.

| Record | |
| --- | --- |
| The model and the system | Put off by the maintainer: there is no Raspberry Pi at hand. CI installs the `arm64` package on ARM and connects to it, and starts the `armhf` one in an emulator |
| The job | Not tried |

## 10. Signed

| | |
| --- | --- |
| Everything passed, or the tasks made of what did not | Everything passed on the laser and on the mill. Task for later: a machine on a Raspberry Pi |
| Signed | 2026-12-22, gashpie |
