// Runs the benchmark's wasm32-wasip1 build under Node, whose V8 is the engine
// Chrome runs wasm with: node --no-warnings run-wasi.mjs BENCH.wasm
import { readFile } from "node:fs/promises";
import { WASI } from "node:wasi";

const wasi = new WASI({ version: "preview1" });
const module = await WebAssembly.compile(await readFile(process.argv[2]));
const instance = await WebAssembly.instantiate(module, wasi.getImportObject());
wasi.start(instance);
