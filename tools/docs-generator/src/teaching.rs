//! Curated reader guidance for generated example pages.
//!
//! Example package metadata remains the inventory source of truth, while this
//! module requires an explicit expected result, controls, concepts, and audio
//! relevance for every published example. Missing entries fail generation.

pub struct ExampleTeaching {
    pub expected: &'static str,
    pub controls: &'static [&'static str],
    pub concepts: &'static [&'static str],
    pub uses_audio: bool,
}

pub fn for_example(package: &str) -> Result<ExampleTeaching, String> {
    Ok(match package {
        "clear-color" => ExampleTeaching {
            expected: "A window or canvas clears to a fixed dark blue color. No input or assets are required.",
            controls: &[],
            concepts: &["The complete `Game` lifecycle with no retained items", "Logical resolution and clear color", "One shared game implementation with a thin native wrapper"],
            uses_audio: false,
        },
        "bouncing-sprite" => ExampleTeaching {
            expected: "The flag starts moving diagonally. Click near the middle of the canvas and release. Let the flag reach an edge. The game reverses one direction of travel and asks for a sound. At a corner it reverses both directions and still asks for just one sound.",
            controls: &[
                "Tap Right and release. The flag keeps moving horizontally. Release before the edge so the next frame can keep the bounce.",
                "Tap Space with no arrow held. The flag keeps its pace. Tap Right again to apply the faster speed. Repeat to slow down.",
                "Hold the mouse button and drag. Each frame the game centers the flag on the pointer, then moves it a small step. Release to let it travel on its own.",
            ],
            concepts: &[
                "In [the shared source](#source-files), find `create_sprite` in `new`. Keep the returned ID so `update_sprite` can move that same flag each frame. See [Draw sprites](@/concepts/atlases-sprites.md) and [`SpriteMutation`](@/reference/sprite-mutation.md).",
                "Follow `speed` in `frame`. Space changes it once per press. Only a nonzero direction copies that speed into `velocity`. Compare [pressed and held buttons](@/concepts/input.md).",
                "Find `max`. The position marks the top left of the flag, so its rightmost position is the screen width minus the flag width. The game waits for image dimensions before testing edges.",
            ],
            uses_audio: true,
        },
        "sprite-animation" => ExampleTeaching {
            expected: "A character sprite cycles through three frames from one sprite sheet without recreating the retained item.",
            controls: &[],
            concepts: &["Creating a sprite sheet and validated regions", "Time-based animation with bounded `dt`", "Changing a sprite through source mutation"],
            uses_audio: false,
        },
        "palette-sprite" => ExampleTeaching {
            expected: "A large pixel-art pattern switches between cool and warm palettes every 600 ms.",
            controls: &[],
            concepts: &["In-memory indexed image data", "Palette variants and index-zero transparency", "Swapping a retained sprite source"],
            uses_audio: false,
        },
        "pcm-stream" => ExampleTeaching {
            expected: "A sine tone plays and the screen tint follows the note, from deep blue at the lowest to warm orange at the highest. In a browser the tone starts with the first click, tap, or key press.",
            controls: &["Left and right arrows step down and up a C major scale", "Space or a click pauses and resumes the tone"],
            concepts: &["Creating a game-fed PCM stream", "Topping the stream up each frame with `pcm_stream_free_frames` and `push_pcm`", "Pausing a stream voice like any playback"],
            uses_audio: true,
        },
        "text-hud" => ExampleTeaching {
            expected: "HUD labels render from one TTF font; the score updates periodically, and one label moves with fractional positioning and starts blinking after three seconds.",
            controls: &[],
            concepts: &["Pending TTF font use in retained text", "Alignment, wrapping, filtering, and text snapping", "Updating text content, position, and visibility without recreating the item"],
            uses_audio: false,
        },
        "two-player-link" => ExampleTeaching {
            expected: "Two games run side by side and connect within about a second. Each shows its own player and the other's, whose place it only knows from the link.",
            controls: &["Arrow keys move the left game's player", "Space sends a hello", "X leaves, and both games say why the link ended", "Space then connects again"],
            concepts: &["Bringing the signals from one game to the other", "Datagrams for what is replaced by the next one, messages for what must arrive", "Trying again when the link takes no message yet", "Handling the end of a link"],
            uses_audio: false,
        },
        "logical-viewport" => ExampleTeaching {
            expected: "A framed scene and HUD report the active logical viewport and pointer coordinates while projection modes change.",
            controls: &["Press V to cycle logical viewport modes", "Move the pointer across projected content and letterbox bars", "Resize the window or browser area to observe fitting"],
            concepts: &["Runtime logical viewport mutation", "Letterbox and integer-scale projection", "Inside-only logical pointer mapping and next-frame input timing"],
            uses_audio: false,
        },
        "blend-clip" => ExampleTeaching {
            expected: "Rows of sprites, text, and a mesh compare blend modes, color transforms, and clipping regions.",
            controls: &[],
            concepts: &["Per-item blend modes and custom weights", "Flash, grayscale, and invert color transforms", "Layer and item clips in local/screen spaces"],
            uses_audio: false,
        },
        "mesh-basics" => ExampleTeaching {
            expected: "Three skewed textured meshes compare image, sprite-region, and palette-variant sources; a repeating strip below them waves.",
            controls: &[],
            concepts: &["Validated indexed triangle geometry", "Mesh UV and wrap rules", "Shared draw state across mesh source kinds", "Editing mesh vertices in place each frame"],
            uses_audio: false,
        },
        "platform-scene" => ExampleTeaching {
            expected: "A small platform scene scrolls around the player, keeps a HUD fixed, starts music after movement, and plays resident effects.",
            controls: &["Arrow Left/Right moves the player", "Space jumps", "P pauses or resumes active music/loop playback", "Collect the gem to trigger a resident loop-region fixture"],
            concepts: &["Named actions across portable player controls", "World-layer camera transform and fixed HUD layer", "Sprite source/flip mutation plus resident and streamed audio"],
            uses_audio: true,
        },
        "custom-loader-sprite-sheet" => ExampleTeaching {
            expected: "A character animates from sprite sheet rectangles parsed by an example-owned XML loader.",
            controls: &[],
            concepts: &["Registering a typed custom loader", "Relative dependent image loading", "Building pending sprite sheet resources after pure metadata is ready"],
            uses_audio: false,
        },
        "background-worker" => ExampleTeaching {
            expected: "Forty-eight colored balls fall, bounce off the walls and each other, and settle; a physics worker simulates them while the game only draws the newest snapshot.",
            controls: &["Space or the primary pointer button throws every ball upward"],
            concepts: &["Registering a `Worker` in `Game::workers` and spawning it", "Keeping one step in flight and drawing `latest()`", "Serde messages that run unchanged on threads and Web Workers"],
            uses_audio: false,
        },
        _ => {
            return Err(format!(
                "example `{package}` is missing curated teaching content in tools/docs-generator/src/teaching.rs"
            ))
        }
    })
}
