#!/bin/sh
# Opens Rezik with a laser, a mill and a plotter that are made of software, to work on it with no
# machine. A change in ui/src shows in the open window at once, a change of the shell builds it again; after a
# change of the server run the script again.
#
# What a machine did in its last job is drawn into target/dev/laser.svg, mill.svg and plotter.svg: the moves that
# it carried out, as they would lie on its table. Open it in a browser. The machines take as long as real ones.
#
# Its settings are in target/dev, apart from an installed Rezik; delete that folder to start anew.
# The server takes only fake machines, and only from this computer.
# Needs node and npm, a Rust toolchain, and the development packages of GTK 3 and WebKitGTK 4.1.
set -eu
cd "$(dirname "$0")/.."
dir=$PWD/target/dev
mkdir -p "$dir"
[ -f "$dir/rezik.toml" ] || cp scripts/dev.toml "$dir/rezik.toml"
[ -d ui/node_modules ] || (cd ui && npm ci)
cargo build -p server

target/debug/rezik-server --dir "$dir" --listen 127.0.0.1:7878 &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT
trap 'exit 130' INT TERM
sleep 1
if ! kill -0 "$server" 2>/dev/null; then
	echo "A server already runs on this computer, maybe one with a real machine. Stop it first:"
	echo "  sudo systemctl stop rezik-server"
	exit 1
fi
cd ui
# The computers that an installed application knows stay unknown to this one.
XDG_DATA_HOME="$dir/data" npx tauri dev
