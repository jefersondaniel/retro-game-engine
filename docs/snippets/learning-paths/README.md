# Learning Path Checkpoints

These five small games supply the compiled source blocks in `/tutorials/`.
Keep game logic in the named modules, using the public engine prelude. Native
binaries and the library entry selection are packaging only. Do not fork game
logic by host. Source anchors and `docs/snippets/manifest.json` connect prose to
compiled Rust; update them together.

They load files by the paths a reader's game uses once the tutorial asset
pack is unzipped in it (`assets/...`). The pack's source is
`docs/tutorial-assets/`, so run from the repository root with that folder as
the content root, for example:

```sh
cargo run -p learning-paths-snippet --features native --bin move-a-sprite -- --content docs/tutorial-assets
```

The other binaries are `animate-a-spritesheet`, `add-text-and-sound`,
`release-a-scene`, and `scroll-a-level`. The wasm library defaults to the
moving sprite game; features `tutorial-animation`, `tutorial-feedback`,
`tutorial-scene`, or `tutorial-scrolling` select the other games. Select one
tutorial feature at a time. Feature precedence for aggregate compile checks is
scene, feedback, animation, scrolling, then moving sprite.
