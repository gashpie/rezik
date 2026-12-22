# Milestone 8: The server and the desktop client apart

## Goal

The maintainer prepares a job in Rezik on one computer and runs it on a machine that is connected to
another computer in the home network. A server without a window runs on the computer of the machine,
also on a Raspberry Pi. The desktop application no longer opens a serial port itself: it is always a
client of a server, on the same computer or in the network.

## Done when

- CI proves it: a client from the network without the key is refused, a web page is refused, a lost
  network is noticed, the smoke test runs the desktop client against a separate server, and the
  packages of the server install and answer on Linux (x86_64, aarch64) and on Windows, and
- the maintainer has gone through `docs/acceptance/m8-server.md` on the computers of the mill and of
  the laser (a Raspberry Pi was put off on 2026-12-22, there is none at hand), and
- Rezik 0.4.0 is released.

## Decisions made for this milestone

- **Two programs, installed apart.** `rezik-server` is the only program that opens the serial port of a
  machine and holds the settings of the machines. The desktop application (`rezik-app`) is the
  editor, the preparation of a job and the panel of the machine; the embedded server is taken out of
  it. The server is a small `main.rs` in the crate `server`, not a new crate.
- **No browser client and no editor in WebAssembly**, by the maintainer's choice. Phones and tablets are
  not served.
- **The command line is small:** `rezik-server` runs the server, `rezik-server key` prints its key.
  `--dir` is the folder of its files (`rezik.toml`, `key`) and `--listen` the address, by default
  `0.0.0.0:7878`. The arguments are read with the standard library.
- **`listen` leaves `rezik.toml`.** The files of 0.3.0 have `127.0.0.1:0` in it, which would hide a
  server from the network; an unknown key is ignored, so such a file works as it is. The move from
  0.3.0 is therefore a copy of the file to the folder of the server, one command in the guide.
- **A mistake in `rezik.toml` never stops the server.** It starts with the default settings, does not
  write the file, and says what was wrong in its `Hello`, which the application shows in the window.
  This replaces `app.config_problem` of the desktop application.
- **One key for a server.** The server makes a random key at its first start and keeps it in the file
  `key`. The user copies it once into the application on another computer, which sends it at every
  connection. A wrong key is refused with a fault of its own. To take the access away, the file is
  deleted and the server restarted, and the new key is entered everywhere; there is no list of
  devices and no code that expires. A client on a loopback address needs no key, so every user of the
  computer of the machine is trusted, and the key is no secret from them.
- **A web page may not control a machine.** The port is fixed and loopback is trusted, so a page open in
  a browser on that computer could connect. The server refuses every `Origin` that is not the one of
  the desktop application (or of the Vite dev server, in a debug build).
- **Plain HTTP, only in the home network.** Nothing is encrypted. The guide says plainly that the server
  must never be reachable from the internet. HTTPS can come later.
- **A machine on another computer.** The panel always says that the machine is elsewhere and where. Start,
  Resume and Continue ask each time with a strong warning, in the application only: a confirmation in
  the protocol would protect nothing. `remote_motion = false` in `rezik.toml` makes the server refuse
  everything that moves the machine from another computer (Start, Resume, Continue, Outline, Go to
  origin, Home, the probe, jogging). It is changed only in the file. Stop, Pause and the end of a jog
  are never refused to a client with the key and never ask.
- **A lost network is noticed.** The server sends its state at least once a second. After three seconds
  of silence the application says that the connection is lost and that Stop does not reach the
  machine, and connects again by itself. The job goes on meanwhile, as it does today when a client
  leaves.
- **Only the client that prepared a job starts it.** With two applications open, one could start what the
  other has just uploaded. The server knows which connection uploaded the job and refuses Start and
  Outline from another one. After a lost connection the job is prepared again.
- **The servers in the application:** "This computer" and those added by address and key. It works with
  one at a time. When a server cannot be reached, the window says so and why.
- **The protocol becomes version 6**, and both programs must speak the same one. When they do not, the
  window says which of the two to update.
- **Platforms of the server.** Linux: a `.deb` with a systemd service (a user `rezik` in the group
  `dialout`) and a `tar.gz`, for x86_64, aarch64 and armv7. Windows: a `zip` with the program and a
  script that makes it start with the computer as a scheduled task and opens the port in the firewall
  for private networks; no library for Windows services. armv7 is only built, and the server for
  Windows is tried only in CI: the maintainer has no such machine, and the guide says so.
- **Dependencies:** `getrandom` (MIT OR Apache-2.0, already in the tree through other crates) for the
  key, and `signal-hook-registry` (MIT OR Apache-2.0), which the feature `signal` of `tokio` needs. The
  maintainer has approved both.
- **The server stops the machine before it ends**, when the service is stopped or the computer is
  switched off: nobody else would switch the spindle off. An installation of a newer version is such a
  stop too, so the guide says to do it when no job runs.
- **Nothing is sent to a real machine by the assistant.** The fake devices and the simulator are used.
- **The version is 0.4.0.** The tag and the publishing wait for the maintainer's word.

## Work packages

Tick a package when its check passes.

### P1: The server as a program

- [x] First of all, a short trial that the window of Tauri may open a WebSocket to another address of the
      network, on Linux and on Windows. Today it only connects to loopback, and the milestone stands
      on this. If it may not, the way is chosen again before anything else is built.
      **It may** (2026-12-22): the whole smoke test ran over an address that is not loopback, on Linux with
      WebKitGTK and on Windows with WebView2 (run 51015289881).
- [x] `rezik-server`, the key, the check of `Origin`, `remote_motion`, the state once a second, a job
      started only by its client, the mistake of the configuration in `Hello`, protocol 6.
- Verified by: the conclusion of the trial written here; tests of the server, with a client that is not
  on loopback; the snapshot `ui/src/lib/protocol.ts`.

### P2: The desktop application as a client

- [x] The embedded server taken out of `ui/src-tauri`; the list of servers; the sign of a machine
      elsewhere and the warnings; the lost connection; both languages.
- Verified by: tests of the UI; the smoke test starts `rezik-server` with fake machines as a process and
  runs against it, on Linux and on Windows.

### P3: Packages of the server

- [x] `.deb` and `tar.gz` for Linux, `zip` with the script for Windows, all in `release.yml`.
- Verified by: CI installs the `.deb` on x86_64 and aarch64 and runs the script on Windows, and connects
  to the server that each has started.

### P4: Documentation and the release prepared

- [x] The guide (the server on a PC, a Raspberry Pi and Windows; the key; the move from 0.3.0; the home
      network only), README, CHANGELOG, architecture, the version 0.4.0, the maintainer's checklist.
- Verified by: the tests of the links and of the versions.

### P5: The maintainer's check and the release

- [ ] `docs/acceptance/m8-server.md`: the move from 0.3.0 on both computers; the key; a job from the
      workstation on the laser and on the mill; the warning; Stop from the workstation; a pulled
      network cable during a job; a restart of the computer; the server on a Raspberry Pi.
- [ ] The tag and the release.
- Verified by: the list, filled in.

## Out of scope

- A browser client, an editor in WebAssembly, phones and tablets
- HTTPS, access from the internet, a key for each device
- Finding servers in the network by themselves
- Several servers in the application at once
- A server for macOS
- Nesting and a library of materials (milestone 9)
- The tasks left by milestone 7: the probe of the mill, a pocket cut too deep, why jogging is not
  offered in a Hold left by another program
