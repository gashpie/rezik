#!/bin/sh
# Runs the smoke test: starts a server with fake machines in a folder of its own, and the
# application against it.
#
# Usage: scripts/smoke.sh SERVER APPLICATION [ARGUMENT...]
# for example: scripts/smoke.sh target/debug/rezik-server xvfb-run -a ui/src-tauri/target/debug/rezik-app
set -eu
server=$1
shift
dir=$(mktemp -d)
echo "fake = true" > "$dir/rezik.toml"
"$server" --dir "$dir" --listen 127.0.0.1:0 > "$dir/log" &
pid=$!
trap 'kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; rm -rf "$dir"' EXIT
tries=0
until address=$(sed -n 's/^listening on //p' "$dir/log" | tr -d '\r') && [ -n "$address" ]; do
	tries=$((tries + 1))
	if [ "$tries" -gt 50 ]; then
		echo "the server did not start"
		exit 1
	fi
	sleep 0.2
done
REZIK_MODE=smoke REZIK_SERVER="$address" "$@"
