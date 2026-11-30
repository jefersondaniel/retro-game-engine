# Tutorial Asset Pack

`assets/` is the folder readers download as `rge-tutorial-assets.zip` and
unzip into their game's folder. The quick start and the tutorials load these
files by paths such as `assets/characters/beige_front.png`, relative to the
game's folder, so the code they copy works unchanged in their own project.

- Every file is CC0 and copied from `examples/assets/`; `assets/CREDITS.txt`
  names each source, and `assets/licenses/` keeps the authors' notes. Only
  add files whose licence lets readers ship them in any game.
- `scripts/pack_tutorial_assets.py` zips `assets/` into the built site
  (`docs/public/downloads/rge-tutorial-assets.zip`) after Zola builds it;
  `scripts/check_docs.sh` and `scripts/build_wasm_gallery.sh` run it, so the
  site link check sees the file the quick start links.
- The snippet crates that supply the tutorials' code
  (`docs/snippets/minimal-game`, `docs/snippets/learning-paths`) use this
  folder as their content root. Run one from the repository root with
  `--content docs/tutorial-assets`, for example
  `cargo run -p learning-paths-snippet --features native --bin move-a-sprite -- --content docs/tutorial-assets`.
