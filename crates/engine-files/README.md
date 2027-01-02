# rge-files

A native host can use `rge-files` to let a game read a large file
without first copying the whole file into a buffer. The operating
system makes the file's bytes available through a read-only memory
mapping. This crate exports nothing on wasm32.

**Writing a game?** Depend on `rge-engine`. Request a fixed asset with
`load_binary_mapped` and collect it with `take_binary_mapped` when ready.
Check `FileBytes::is_mapped` to see whether you got a mapping or a copy.

Keep the file unchanged until the last copy of the `FileBytes` handle
is gone. Shortening a mapped file can crash the game. Use `load_binary`
for files that might change.

## Writing a host

Use `engine_files::directory_source` with the content folder and the
game's path case policy. For a region of an open file, pass the file,
byte offset and length to `engine_files::map_file`.

The directory source uses `engine_core::host::map_or_read`. If mapping
runs out of memory, the load fails. Other mapping errors produce a
warning and a normal read. If address space is tight, request smaller
[byte ranges](https://jefersondaniel.com/retro-game-engine/advanced/large-files/).

These host APIs can change. Keep `rge-files` and `rge-core` on the same
release.
