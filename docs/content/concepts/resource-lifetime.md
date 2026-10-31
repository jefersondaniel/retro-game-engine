+++
title = "Resource Lifetime And Stale Handles"
weight = 160
+++

## Handles Are Keys, Not Owners

Asset handles such as `Image`, `Sound`, `Font`, `AtlasRegion`, and `Handle<T>`
are small `Copy` keys into runtime-owned stores. Copying a handle does not clone
the resource or extend an ownership count. Dropping a copy does nothing.

Built-in resource handles, renderer item/layer IDs, audio group IDs, and
playback handles carry private process-local owner identity. Equal local debug
IDs from independently built runtimes therefore cannot alias. Custom hosts must
construct `Assets`, `Renderer`, and `Audio` from one
`engine_core::host::RuntimeBuilder`; ordinary game code receives those facades
through `FrameContext`.

The subsystem owner controls lifetime explicitly:

| Resource | Release operation |
|---|---|
| Generic custom asset | `Assets::unload(handle)` |
| Binary asset | `Assets::unload_binary(asset)` |
| Image / indexed image | `Renderer::unload_image` / `unload_indexed_image` |
| Palette variant | `Renderer::destroy_palette_variant` |
| Atlas / region | `Renderer::destroy_atlas` / `destroy_atlas_region` |
| Font | `Renderer::unload_font` |
| Sound | `Audio::unload_sound` |

This makes teardown deterministic and keeps backend cleanup in the subsystem
that owns it.

## Retained IDs

Layers, sprites, meshes, text items, and audio groups are runtime objects with
opaque IDs. Destroy them explicitly:

```rust
ctx.renderer.destroy_item(self.player)?;
ctx.renderer.destroy_layer(self.world_layer)?;
ctx.audio.destroy_group(self.voice_group)?;
```

`PlaybackHandle` is an event/transport handle rather than a retained resource
ID. `stop`, `pause`, `resume`, and `set_params` accept a playback that has
already stopped or finished as a no-op. Those transport operations also treat a
foreign playback handle as a no-op, so an equal local ID cannot affect another
runtime's voice.

## Idempotence, Cascades, And Stale Access

Unload and destroy operations are idempotent: cleanup code may call them more
than once. Operations that require a live entry return `StaleHandle` through
`anyhow::Error` after release instead of panicking.

Generation checks ensure an old key never resolves to an unrelated resource
that later reused the same storage slot.

Using a built-in resource handle or retained item/layer/group ID with the wrong
runtime owner in a non-idempotent operation returns a context-wrapped,
downcastable `StaleHandle` before mutation. Foreign unload/destroy calls and
foreign playback transport remain no-ops and cannot affect the true owner.

Cascades preserve the retained graph:

- destroying a layer destroys its sprites, meshes, and text items;
- unloading an image invalidates dependent atlases/regions and removes drawable
  content that can no longer resolve;
- unloading a font invalidates text that references it;
- destroying an audio group stops its members;
- unloading a sound removes backend state and stops queued/active playback for
  that sound.

## Handling A Stale Error

Most game code should propagate the error with `?`. Tools or teardown code can
downcast when the distinction matters:

```rust
if let Err(error) = ctx.renderer.update_sprite(self.sprite, mutation) {
    if error.downcast_ref::<engine::StaleHandle>().is_none() {
        return Err(error);
    }
}
```

Avoid persisting raw debug IDs. Handles and IDs are opaque process-local keys,
not save-file identities.

**Next:** [Layers and Transforms](/concepts/layers-transforms/) builds the
retained scene graph whose lifetime you now understand.
