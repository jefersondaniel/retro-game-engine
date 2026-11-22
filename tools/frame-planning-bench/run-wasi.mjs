// Runs the benchmark's wasm32-wasip1 build under Node, whose V8 is the engine
// Chrome runs wasm with: node --no-warnings run-wasi.mjs BENCH.wasm [FRAMES]
import { readFile } from "node:fs/promises";
import { WASI } from "node:wasi";

const [, , wasm, ...rest] = process.argv;
const wasi = new WASI({ version: "preview1", args: [wasm, ...rest] });
const module = await WebAssembly.compile(await readFile(wasm));
const instance = await WebAssembly.instantiate(module, wasi.getImportObject());
wasi.start(instance);
