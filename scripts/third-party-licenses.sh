#!/bin/sh
# Writes THIRD-PARTY-LICENSES.txt, which goes into every package of the application: the licences of
# the Rust crates that it is built of (with `cargo about`, see about.toml) and of the JavaScript
# packages that are in its window; and THIRD-PARTY-LICENSES-server.txt for those of rezik-server. Needs `cargo install cargo-about --locked --features cli` and
# `npm ci` in ui/. It fails when a dependency has a licence that about.toml does not accept.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
out=THIRD-PARTY-LICENSES.txt
server=THIRD-PARTY-LICENSES-server.txt

cargo about generate --manifest-path crates/server/Cargo.toml --config about.toml --fail about.hbs > "$server.new"
mv "$server.new" "$server"

cargo about generate --manifest-path ui/src-tauri/Cargo.toml --config about.toml --fail about.hbs > "$out.new"

cat >> "$out.new" <<'TEXT'

================================================================================
JavaScript packages
================================================================================
TEXT
(cd ui && npm ls --omit=dev --all --parseable) | sort -u | node -e '
const fs = require("fs"), path = require("path");
const root = path.resolve("ui");
let found = 0;
for (const dir of fs.readFileSync(0, "utf8").split("\n").filter(Boolean)) {
  if (path.resolve(dir) === root) continue;
  const pkg = JSON.parse(fs.readFileSync(path.join(dir, "package.json"), "utf8"));
  if (!pkg.license) throw new Error(`${pkg.name} states no licence`);
  if (/GPL/i.test(pkg.license) && !/\bOR\b/.test(pkg.license)) throw new Error(`${pkg.name} is ${pkg.license}`);
  const file = fs.readdirSync(dir).find((name) => /^(licen[sc]e|copying)/i.test(name));
  console.log(`\n--------------------------------------------------------------------------------\n${pkg.name} ${pkg.version}  (${pkg.license})\n--------------------------------------------------------------------------------\n`);
  console.log(file ? fs.readFileSync(path.join(dir, file), "utf8").trim() : `(the package has no licence file; its licence is ${pkg.license})`);
  found++;
}
if (found === 0) throw new Error("no JavaScript package was found: run npm ci in ui/");
' >> "$out.new"

mv "$out.new" "$out"
echo "$root/$out"
