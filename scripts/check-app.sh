#!/bin/sh
# Looks at this computer and says what the application needs to run. It only reads.
set -u
cd "$(dirname "$0")"
problems=0
problem() {
	echo "PROBLEM: $*"
	problems=$((problems + 1))
}

echo "system   $(uname -srm)"
echo "glibc    $(ldd --version 2>&1 | head -1)"

if [ ! -x ./rezik-app ]; then
	problem "./rezik-app is not here or not executable"
else
	missing=$(ldd ./rezik-app 2>&1 | grep "not found")
	if [ -n "$missing" ]; then
		echo "$missing"
		problem "the application needs more than this computer has. On Arch and Manjaro: sudo pacman -S webkit2gtk-4.1 gtk3"
	else
		echo "libraries  all found"
	fi
fi

if [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
	problem "there is no display (DISPLAY and WAYLAND_DISPLAY are empty), the window cannot open"
fi

if [ "$problems" -eq 0 ]; then
	echo "Everything is in order."
else
	echo "$problems problem(s) to solve."
fi
exit "$problems"
