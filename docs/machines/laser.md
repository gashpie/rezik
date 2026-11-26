# Laser

Captured by the maintainer on 2026-11-17 on the real machine. The output is raw,
as the controller printed it.

## `$I`

```
[VER:1.5C.20220217:]
[OPT:PHBSW]
[MSG:Using machine:LASER_ENGRAVER]
[MSG:Mode=AP:SSDI=GRBL_ESP127:IP=192.168.0.1:MAC=58-BF-25-8F-B2-C5]
[MSG:No BT]
ok
```

## `$$`

```
$0=3
$1=250
$2=2
$3=1
$4=0
$5=1
$6=0
$10=1
$11=0.010
$12=0.002
$13=0
$20=0
$21=0
$22=1
$23=3
$24=200.000
$25=2000.000
$26=250.000
$27=3.000
$30=1000.000
$31=0.000
$32=1
$100=80.000
$101=80.000
$102=80.000
$103=80.000
$104=80.000
$105=80.000
$110=10000.000
$111=10000.000
$112=10000.000
$113=10000.000
$114=10000.000
$115=10000.000
$120=800.000
$121=800.000
$122=800.000
$123=800.000
$124=800.000
$125=800.000
$130=810.000
$131=460.000
$132=460.000
$133=810.000
$134=460.000
$135=460.000
ok
```

## Calibration (milestone 2, 2026-11-26)

From `docs/acceptance/m2-first-cut.md`, measured by the maintainer on the real machine:

- The drawing's y (down in an SVG) moves the head **away from the operator**, and its x moves it to
  the right. So the profile has `invert_y = true`; x and the axes are not changed.
- A rectangle of 100 × 50 mm measured 99.77 × 49.76 mm on paper with a caliper, within the accepted
  0.5 mm, so the scale stays 1.0 (`scale_x = 1.0023`, `scale_y = 1.0048` would correct it, to be measured
  again on a stiff material).
- Stop in a cut and in a hold leaves the laser dark at once and the machine idle, and a pause burns no dot.

```toml
[machine]
port = "/dev/ttyUSB1"
baud = 115200

[machine.profile]
power_max = 1000
invert_y = true
```
