#!/bin/sh
# Runs the four E3 streaming runs on a real laser and saves the output to a file.
#
# Usage: ./run-e3.sh [PORT] [BAUD]        (default /dev/ttyUSB0 115200)
#
# It asks once before it moves anything. The head moves relative to where it
# stands and the laser stays dark (S0). Use the machine's own stop if needed.
# A machine in alarm or in the door state is left alone. UNLOCK=1 ./run-e3.sh PORT sends
# $X and a soft reset to clear it first (check that the head is free, both skip the
# machine's own lock).
# For a short dry run on a simulator: LINES=100 PAUSE=1 ./run-e3.sh PORT
set -u
cd "$(dirname "$0")"

port=${1:-/dev/ttyUSB0}
baud=${2:-115200}
lines=${LINES:-20000}
pause=${PAUSE:-15}
bin=./stream_test

[ -x "$bin" ] || { echo "$bin not found or not executable" >&2; exit 2; }
[ -e "$port" ] || { echo "$port does not exist, check the cable and the port name" >&2; exit 2; }
if [ ! -r "$port" ] || [ ! -w "$port" ]; then
	echo "no permission for $port, add yourself to the group that owns it:" >&2
	ls -l "$port" >&2
	exit 2
fi

# Room needed in Y: a row step is 0.1 mm and a row has lines/(segments per row + 1) steps.
room=$(awk -v n="$lines" 'BEGIN { printf "%.0f", 2 * n / 41 * 0.1 + 2 * n / 401 * 0.1 + 1 }')
echo "E3 streaming test on $port at $baud baud, $lines lines per run, four runs."
echo "The head moves up to 20 mm to the right and about $room mm up from where it stands,"
echo "the laser stays dark. Park the head with that much free room."
[ -n "${UNLOCK:-}" ] && echo "If the machine is locked (alarm or door state), \$X and a soft reset are sent."
printf 'Type yes to start: '
read -r answer
[ "$answer" = "yes" ] || { echo "not started"; exit 1; }

out="e3-result-$(date +%Y%m%d-%H%M%S).txt"
run() {
	title=$1
	shift
	echo
	echo "=== run $title"
	printf 'yes\n' | "$bin" --port "$port" --baud "$baud" --lines "$lines" ${UNLOCK:+--unlock} "$@" || {
		echo "RUN FAILED, the remaining runs are skipped"
		return 1
	}
	echo "waiting $pause s for the machine to finish its motion"
	sleep "$pause"
}

{
	echo "date     $(date -Is)"
	echo "host     $(uname -srm)"
	echo "binary   $(sha256sum "$bin" | cut -c1-16)"
	run "1: counting, 0.5 mm at F3000" --mode counting --segment 0.5 --feed 3000 &&
		run "2: sync, 0.5 mm at F3000" --mode sync --segment 0.5 --feed 3000 &&
		run "3: counting, 0.05 mm at F6000" --mode counting --segment 0.05 --feed 6000 &&
		run "4: sync, 0.05 mm at F6000" --mode sync --segment 0.05 --feed 6000 &&
		echo && echo "ALL RUNS DONE"
} 2>&1 | tee "$out"
echo
echo "The output is saved in $(pwd)/$out, paste it into the conversation."
