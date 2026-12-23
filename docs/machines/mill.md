# Mill

Two Trees TTC450 Ultra CNC mill (the firmware reports `LKS_TTC-450Ultra`).
Captured by the maintainer on the real machine, saved on 2026-11-17. The output is raw, as the controller printed it. The `>>>`
lines are the commands that were sent.

## `$I`

```
>>> $I
[VER:1.1h,20250811:]
[OPT:VMPH,63,511]
[MSG:mechine:LKS_TTC-450Ultra]
[FW_Version:1.0.41,20250722]
ok
```

## `$$`

```
>>> $$
$0 = 10    (Step pulse time, microseconds)
$1 = 25    (Step idle delay, milliseconds)
$2 = 0    (Step pulse invert, mask)
$3 = 0    (Step direction invert, mask)
$4 = 0    (Invert step enable pin, boolean)
$5 = 1    (Invert limit pins, boolean)
$6 = 0    (Invert probe pin, boolean)
$10 = 1    (Status report options, mask)
$11 = 0.010    (Junction deviation, millimeters)
$12 = 0.002    (Arc tolerance, millimeters)
$13 = 0    (Report in inches, boolean)
$20 = 0    (Soft limits enable, boolean)
$21 = 1    (Hard limits enable, boolean)
$22 = 1    (Homing cycle enable, boolean)
$23 = 3    (Homing direction invert, mask)
$24 = 1500.000    (Homing locate feed rate, mm/min)
$25 = 3000.000    (Homing search seek rate, mm/min)
$26 = 250    (Homing switch debounce delay, milliseconds)
$27 = 3.000    (Homing switch pull-off distance, millimeters)
$28 = 1000.000
$30 = 10000    (Maximum spindle speed, RPM)
$31 = 0    (Minimum spindle speed, RPM)
$32 = 0    (Laser-mode enable, boolean)
$41 = 1
$43 = 0
$44 = 1
$47 = 1
$48 = 1
$55 = 1
$80 = 5.000
$81 = 5.000
$82 = 5.000
$453 = 0.000
$454 = 3.000
$455 = 6.000
$456 = 300.000
$457 = 300.000
$100 = 533.000    (X-axis travel resolution, step/mm)
$101 = 533.000    (Y-axis travel resolution, step/mm)
$102 = 800.000    (Z-axis travel resolution, step/mm)
$103 = 80.000
$110 = 3000.000    (X-axis maximum rate, mm/min)
$111 = 3000.000    (Y-axis maximum rate, mm/min)
$112 = 800.000    (Z-axis maximum rate, mm/min)
$113 = 1000.000
$120 = 500.000    (X-axis acceleration, mm/sec^2)
$121 = 500.000    (Y-axis acceleration, mm/sec^2)
$122 = 500.000    (Z-axis acceleration, mm/sec^2)
$123 = 500.000
$130 = 465.000    (X-axis maximum travel, millimeters)
$131 = 465.000    (Y-axis maximum travel, millimeters)
$132 = 100.000    (Z-axis maximum travel, millimeters)
$133 = 5000.000
ok
```

## Limit switches

Vendor sources claim limit switches on all axes, and `$21=1`, `$22=1` and `$5=1` are
set. In practice they do not work: running homing (`$H`) from Universal G-code
Sender on 2026-11-17 drove the axes into the stops with the motors grinding.
Treat the mill as having no limit switches. Never send `$H` to this machine.

## Spindle speed

The control box has a potentiometer for the speed of the spindle, and the maintainer sets the speed there. On
2026-12-23 a job whose layer asked for a lower speed did not turn slower, so the `S` of the program probably
has no effect on this mill. Turning the spindle on and off from the program works.
