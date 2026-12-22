#!/bin/sh
# Installs rezik-server as a service on a Linux with systemd that takes no .deb.
#
# Usage: sudo ./install.sh          installs it, or a newer version over an older one
#        sudo ./install.sh remove   removes it; the settings stay in /var/lib/rezik
set -eu
cd "$(dirname "$0")"
unit=/etc/systemd/system/rezik-server.service
program=/usr/local/bin/rezik-server
if [ "$(id -u)" -ne 0 ]; then
	echo "Run it as root: sudo $0 $*"
	exit 1
fi
if [ "${1:-}" = remove ]; then
	systemctl disable --now rezik-server
	rm -f "$unit" "$program"
	systemctl daemon-reload
	exit 0
fi
# Debian and Fedora call the group of the serial ports dialout, Arch and Manjaro uucp.
group=dialout
getent group "$group" > /dev/null || group=uucp
getent passwd rezik > /dev/null || useradd --system --user-group --no-create-home --home-dir /var/lib/rezik --shell /usr/sbin/nologin rezik
# Another file takes the place of the program: one that runs cannot be written over.
install -m 755 rezik-server "$program.new"
mv "$program.new" "$program"
sed "s|/usr/bin/rezik-server|$program|; s/=dialout$/=$group/" rezik-server.service > "$unit"
systemctl daemon-reload
systemctl enable rezik-server
systemctl restart rezik-server
systemctl --no-pager --lines=5 status rezik-server
