#!/bin/sh
# Looks at this computer and says what the first test of Vojeto on the laser needs. It only reads:
# it changes nothing and opens no serial port.
#
# Usage: ./check-app.sh [PORT]        (default /dev/ttyUSB1)
set -u
cd "$(dirname "$0")"
port=${1:-/dev/ttyUSB1}
problems=0
problem() {
	echo "PROBLEM: $*"
	problems=$((problems + 1))
}

echo "system   $(uname -srm)"
echo "glibc    $(ldd --version 2>&1 | head -1)"

if [ ! -x ./vojeto-app ]; then
	problem "./vojeto-app is not here or not executable"
else
	missing=$(ldd ./vojeto-app 2>&1 | grep "not found")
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

if [ ! -e "$port" ]; then
	problem "$port does not exist. Is the laser plugged in and switched on? Look at: ls -l /dev/serial/by-id/ /dev/ttyUSB* /dev/ttyACM*"
else
	ls -l "$port"
	group=$(stat -c %G "$port")
	if ! id -nG | tr ' ' '\n' | grep -qx "$group"; then
		problem "you are not in the group $group that owns $port. Add yourself and log in again: sudo usermod -aG $group $USER"
	elif [ ! -r "$port" ] || [ ! -w "$port" ]; then
		problem "$port cannot be read and written by you"
	else
		echo "port       $port can be read and written"
	fi
fi

config=${VOJETO_CONFIG:-$HOME/.config/org.vojeto.app/vojeto.toml}
if [ -f "$config" ]; then
	echo "config     $config"
else
	problem "there is no configuration in $config. Copy the example: mkdir -p $(dirname "$config") && cp vojeto.example.toml $config"
fi

if [ "$problems" -eq 0 ]; then
	echo "Everything is in order."
else
	echo "$problems problem(s) to solve."
fi
exit "$problems"
