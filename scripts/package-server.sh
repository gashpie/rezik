#!/bin/sh
# Builds rezik-server as one static file for each platform of Linux and packs it as a .deb and as
# a .tar.gz with install.sh, into target/server. Needs the targets of Rust (`rustup target add` of
# the three below) and dpkg-deb; without dpkg-deb only the archives are made.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
out=target/server
rm -rf "$out"
mkdir -p "$out"

# The target of Rust, the architecture of Debian, the name of the archive.
for platform in \
	x86_64-unknown-linux-musl:amd64:x86_64 \
	aarch64-unknown-linux-musl:arm64:aarch64 \
	armv7-unknown-linux-musleabihf:armhf:armv7; do
	target=${platform%%:*}
	rest=${platform#*:}
	debian=${rest%:*}
	name=rezik-server-${rest#*:}
	# The linker of Rust makes the programs of every platform, with no other compiler.
	RUSTFLAGS="-C linker=rust-lld" cargo build --release -p server --target "$target" >&2
	program=target/$target/release/rezik-server

	mkdir "$out/$name"
	cp "$program" packaging/server/rezik-server.service packaging/server/install.sh "$out/$name/"
	cp LICENSE-MIT LICENSE-APACHE docs/guide.md "$out/$name/"
	# The licences of the libraries, when they were made (scripts/third-party-licenses.sh).
	licences=THIRD-PARTY-LICENSES-server.txt
	if [ -f "$licences" ]; then cp "$licences" "$out/$name/THIRD-PARTY-LICENSES.txt"; fi
	tar -C "$out" --owner=0 --group=0 -czf "$out/$name.tar.gz" "$name"

	if command -v dpkg-deb > /dev/null; then
		deb=$out/deb
		doc=$deb/usr/share/doc/rezik-server
		mkdir -p "$deb/DEBIAN" "$deb/usr/bin" "$deb/usr/lib/systemd/system" "$doc"
		install -m 755 "$program" "$deb/usr/bin/"
		install -m 644 packaging/server/rezik-server.service "$deb/usr/lib/systemd/system/"
		cp LICENSE-MIT LICENSE-APACHE "$doc/"
		if [ -f "$licences" ]; then cp "$licences" "$doc/THIRD-PARTY-LICENSES.txt"; fi
		install -m 755 packaging/server/postinst packaging/server/prerm packaging/server/postrm "$deb/DEBIAN/"
		cat > "$deb/DEBIAN/control" <<TEXT
Package: rezik-server
Version: $version
Architecture: $debian
Maintainer: gashpie <https://github.com/gashpie/rezik/issues>
Depends: passwd
Section: misc
Priority: optional
Homepage: https://github.com/gashpie/rezik
Description: Drives a laser, a plotter or a mill for the application Rezik
 The program that opens the serial port of the machine. The desktop application connects to it
 from the same computer or from the home network.
TEXT
		dpkg-deb --root-owner-group --build "$deb" "$out/rezik-server_${version}_$debian.deb" >&2
		rm -r "$deb"
	fi
	rm -r "${out:?}/$name"
done
ls "$out"
