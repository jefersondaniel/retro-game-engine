// Web Worker bootstrap for engine workers (ADR 0022).
//
// A worker runs its own copy of the game: it imports the same wasm-bindgen
// glue module, instantiates the already compiled WebAssembly.Module sent by
// the page, and hands control to the exported `__engine_worker_main`. The
// glue's URL is not known at build time (games choose the output name), so
// `engine_worker_setup` reads it from the call stack: this function is called
// from a glue import shim, so the first script URL on the stack that is not
// this file is the glue module. When that fails, Rust runs workers inline.

const BOOTSTRAP = `
self.onmessage = async (event) => {
  self.onmessage = null;
  const [glueUrl, module, name, start] = event.data;
  let glue;
  try {
    glue = await import(glueUrl);
    await glue.default({ module_or_path: module });
  } catch (error) {
    self.postMessage([3, String((error && error.stack) || error)]);
    return;
  }
  glue.__engine_worker_main(name, start);
};
`;

let glueUrl;
let scriptUrl;
let setupFailure;

function findGlueUrl() {
  const own = import.meta.url;
  const stack = new Error().stack || "";
  const urls = stack.match(/(?:https?|file):\/\/[^\s()'"@]+?\.m?js(?=[:?#)\s]|$)/g) || [];
  return urls.find((url) => url !== own && !url.includes("/snippets/"));
}

// Idempotent: the game's workers and the engine's decode workers share it.
export function engine_worker_setup() {
  if (scriptUrl || setupFailure) {
    return setupFailure;
  }
  if (typeof Worker !== "function" || typeof Blob !== "function") {
    setupFailure = "this browser has no Web Workers";
    return setupFailure;
  }
  glueUrl = findGlueUrl();
  if (!glueUrl) {
    setupFailure = "could not find the wasm-bindgen JavaScript module URL";
    return setupFailure;
  }
  scriptUrl = URL.createObjectURL(new Blob([BOOTSTRAP], { type: "text/javascript" }));
  return undefined;
}

export function engine_worker_spawn(module, name, start) {
  const worker = new Worker(scriptUrl, { type: "module", name: `engine-worker-${name}` });
  worker.postMessage([glueUrl, module, name, start], [start]);
  return worker;
}

export function engine_in_worker() {
  return typeof WorkerGlobalScope !== "undefined" && self instanceof WorkerGlobalScope;
}
