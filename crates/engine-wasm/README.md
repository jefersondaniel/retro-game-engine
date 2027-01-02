# rge-wasm

`rge-wasm` runs a game in a browser. It draws to a canvas with WebGL,
handles keyboard, pointer and touch input, and sends sound to Web Audio.

Depend on `rge-engine`. Building for `wasm32-unknown-unknown` selects
this host automatically. Keep `engine::run!` in the game library.
You don't need a web feature or a direct dependency on this crate.

Use [the web export guide](https://jefersondaniel.com/retro-game-engine/advanced/web/)
to build and serve the game. Keep the generated scripts, WebAssembly
module and assets together. If a game works at the site root but
fails in a subfolder, check the browser's network panel for requests
that leave that subfolder.

A player finished a round on a locally served custom page under a
subfolder. That trial didn't cover a public server or a physical phone.
Use the [browser checks](https://jefersondaniel.com/retro-game-engine/advanced/web-checks/)
to test your deployment.
