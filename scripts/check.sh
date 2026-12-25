#!/bin/sh
# Everything that CI checks on Linux, in about a minute once it was built: the format, the lints, the tests,
# the UI, and the smoke test in a window that is not seen. Prints what failed, and ends with 1 then.
# The logs are in target/check. With `sim` also the tests on grbl-sim (needs socat, git and a C compiler).
#
# Usage: scripts/check.sh [sim]
set -u
cd "$(dirname "$0")/.."
logs=$PWD/target/check
rm -rf "$logs"
mkdir -p "$logs"

# Runs a check, NAME COMMAND..., and keeps what it said.
run() {
	name=$1
	shift
	if "$@" > "$logs/$name.log" 2>&1; then
		echo "ok      $name"
	else
		echo "FAILED  $name"
		echo "$name" >> "$logs/failed"
	fi
}

shell=ui/src-tauri/Cargo.toml
[ -d ui/node_modules ] || run npm-ci npm --prefix ui ci
{
	run format cargo fmt --all -- --check
	run lints cargo clippy --workspace --all-targets -- -D warnings
	run tests cargo test --workspace
	run server cargo build -p server
} &
{
	# In English as on GitHub, whatever the language of this computer is.
	run ui-tests env LC_ALL=en_US.UTF-8 npm --prefix ui test
	run ui-build npm --prefix ui run build
	touch ui/src-tauri/build.rs # the page is built into the program
	run shell-format cargo fmt --manifest-path "$shell" -- --check
	run shell-lints cargo clippy --manifest-path "$shell" --all-targets -- -D warnings
	run shell-tests cargo test --manifest-path "$shell"
	run shell-build cargo build --manifest-path "$shell"
} &
wait
# On Wayland the window would open on the real screen without the first line.
run smoke env -u WAYLAND_DISPLAY GDK_BACKEND=x11 \
	scripts/smoke.sh target/debug/rezik-server timeout 170 xvfb-run -a ui/src-tauri/target/debug/rezik-app &
if [ "${1:-}" = sim ]; then
	run sim-build scripts/build-grbl-sim.sh
	GRBL_SIM=$(tail -1 "$logs/sim-build.log")
	export GRBL_SIM
	run sim-testkit cargo test -p testkit -- --ignored
	run sim-driver cargo test -p machine --test grbl_sim -- --ignored --skip corners_take
	# It measures time, and beside the others the simulator does not get enough of the processor.
	run sim-time cargo test -p machine --test grbl_sim -- --ignored corners_take
	run sim-server cargo test -p server --test sim -- --ignored --test-threads=1
fi
wait

[ -f "$logs/failed" ] || exit 0
while read -r name; do
	echo
	echo "== $name: $logs/$name.log"
	tail -30 "$logs/$name.log"
done < "$logs/failed"
exit 1
