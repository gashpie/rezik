// Loads a WebAssembly probe in Node and compares its numbers with the native ones.
// usage: node run.mjs NAME FILE.wasm NATIVE.txt [GLUE.js]
// With GLUE.js (made by wasm-bindgen --target nodejs) the module is run through its glue code.
// Exit codes: 0 runs on its own, 4 runs only with a WASI shim, 3 needs glue code, 1 wrong numbers.
import { readFileSync } from "node:fs";

const [, , name, wasmFile, nativeFile, glueFile] = process.argv;
const module = new WebAssembly.Module(readFileSync(wasmFile));
const imports = WebAssembly.Module.imports(module);

// A module with no imports runs on its own. A module that only needs WASI (the C library of
// a C++ dependency) runs with the WASI shim of Node, which a browser does not have. A module
// with other imports is glue code (wasm-bindgen) and runs through the glue.
let shim = null;
let exports;
if (glueFile) {
  const { createRequire } = await import("node:module");
  const { resolve } = await import("node:path");
  exports = createRequire(import.meta.url)(resolve(glueFile));
} else if (imports.length === 0) {
  exports = new WebAssembly.Instance(module, {}).exports;
} else if (imports.every((i) => i.module === "wasi_snapshot_preview1")) {
  const { WASI } = await import("node:wasi");
  shim = new WASI({ version: "preview1" });
  const instance = new WebAssembly.Instance(module, shim.getImportObject());
  shim.initialize(instance);
  exports = instance.exports;
} else {
  const list = imports.map((i) => `${i.module}.${i.name}`).join(", ");
  console.log(`${name}: NEEDS GLUE CODE (${imports.length} imports): ${list.slice(0, 300)}`);
  process.exit(3);
}
const lines = readFileSync(nativeFile, "utf8").trim().split("\n");
const native = lines
  .filter((line) => !line.startsWith("#"))
  .map((line) => {
    const [index, label, value] = line.split(" ");
    return { index: Number(index), label, value: Number(value) };
  });
const nativeMs = lines.find((line) => line.startsWith("# elapsed_ms"))?.split(" ")[2];

// The first call computes everything, which for a nesting takes a while.
const started = performance.now();
const count = exports.e2_count();
const wasmMs = performance.now() - started;

let bad = 0;
if (count !== native.length) {
  console.log(`${name}: the module has ${count} values, native ${native.length}`);
  bad++;
}
for (const { index, label, value } of native) {
  const wasm = exports.e2_value(index);
  // Numbers called info_ only show how it went, they are not compared.
  const info = label.startsWith("info_");
  const same = info || Math.abs(wasm - value) <= 1e-9 * Math.max(1, Math.abs(value));
  if (!same) bad++;
  const verdict = info ? "(shown, not compared)" : same ? "same" : "DIFFERENT";
  console.log(`${name}: ${label.padEnd(16)} native ${String(value).padEnd(22)} wasm ${String(wasm).padEnd(22)} ${verdict}`);
}
if (nativeMs !== undefined) {
  console.log(`${name}: time of the first call: native ${nativeMs} ms, wasm ${wasmMs.toFixed(0)} ms`);
}
const kb = (readFileSync(wasmFile).length / 1024).toFixed(0);
if (bad > 0) {
  console.log(`${name}: FAILED, ${kb} kB`);
  process.exit(1);
}
// Exit code 4: the numbers are right, but only with the WASI shim of Node.
console.log(`${name}: OK${shim ? ", ONLY WITH A WASI SHIM (" + imports.length + " imports)" : ""}, ${kb} kB`);
process.exit(shim ? 4 : 0);
