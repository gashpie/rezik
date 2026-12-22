#!/bin/sh
# Asks a running rezik-server for its greeting, as a client does, and prints what it says.
#
# Usage: scripts/check-server.sh ADDRESS:PORT [KEY]
# It fails when nothing says Hello, and when the server refuses the key.
set -eu
tries=0
while :; do
	# curl ends by its time limit, because the server goes on speaking.
	said=$(curl -s -N --http1.1 --max-time 2 -H "Connection: Upgrade" -H "Upgrade: websocket" \
		-H "Sec-WebSocket-Version: 13" -H "Sec-WebSocket-Key: cmV6aWstc2VydmVyLXRlc3Q=" \
		"http://$1/ws${2:+?key=$2}" | tr -cd '[:print:]' || true)
	case $said in *'"type":"Hello"'*) break ;; esac
	tries=$((tries + 1))
	if [ "$tries" -gt 15 ]; then
		echo "no server says Hello on $1"
		exit 1
	fi
	sleep 1
done
echo "$said" | cut -c1-300
case $said in *WrongKey*) exit 3 ;; esac
