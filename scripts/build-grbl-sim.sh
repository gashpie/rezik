#!/bin/sh
# Builds the grbl-sim simulator of classic GRBL 1.1h and prints the path of the binary.
#
# grbl and grbl-sim are GPL-3.0. They are only a test tool: they are cloned and built
# outside of the sources (default: target/grbl-sim, which is ignored by git), never
# committed and never linked. Our tests only talk to the binary over a virtual serial port.
#
# Needs git, make and a C compiler. Set GRBL_SIM_DIR to build somewhere else.
set -eu

GRBL_REV=40eb439bf2afc4c6f3003836c396e183ba72c45b # tag v1.1h.20190825
SIM_REV=9bdd1654c7eb6cacf03e35340b38c962bcebe013

root=$(cd "$(dirname "$0")/.." && pwd)
dir=${GRBL_SIM_DIR:-$root/target/grbl-sim}
sim_dir=$dir/grbl/grbl/grbl-sim # grbl-sim has to live inside the grbl sources

if [ ! -d "$dir/grbl" ]; then
	mkdir -p "$dir"
	git clone -q https://github.com/gnea/grbl.git "$dir/grbl" >&2
fi
git -C "$dir/grbl" checkout -q "$GRBL_REV" >&2

if [ ! -d "$sim_dir" ]; then
	git clone -q https://github.com/grbl/grbl-sim.git "$sim_dir" >&2
fi
git -C "$sim_dir" checkout -q "$SIM_REV" >&2

# -fcommon: the sources define the same global in several files, which GCC 10 and
# newer reject by default.
make -C "$sim_dir" new FLAGS="-g -O3 -fcommon" >&2

echo "$sim_dir/grbl_sim.exe"
