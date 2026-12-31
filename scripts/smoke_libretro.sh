#!/usr/bin/env bash
# Build and validate a shared game core using installed RetroArch and Mesa.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
output="${LIBRETRO_SMOKE_OUTPUT:-$repo_root/target/libretro-smoke}"
mkdir -p "$output/content"
output="$(cd "$output" && pwd)"
ln -sfn "$repo_root/examples" "$output/content/examples"
touch "$output/content/game.rge"
cargo build -p host-conformance -p platform-scene --features libretro --lib
# One output-size check (ADR 0100) at GLES $version: the scenario's name,
# then the frontend's settings for it.
scenario() {
    python3 scripts/tests/libretro_frontend.py \
        --core target/debug/libhost_conformance.so --content "$output/content/game.rge" \
        --gles "$version" --output "$output/gles$version-$1" --output-scenario "$@"
}
for version in 2 3; do
    python3 scripts/tests/libretro_frontend.py \
        --core target/debug/libhost_conformance.so --content "$output/content/game.rge" \
        --gles "$version" --output "$output/gles$version" --host-conformance
    # The same frames with every untinted program refused, drawn by the
    # general ones instead, must match bit for bit (ADR 0086).
    python3 scripts/tests/libretro_frontend.py \
        --core target/debug/libhost_conformance.so --content "$output/content/game.rge" \
        --gles "$version" --output "$output/gles$version-general" --host-conformance \
        --refuse-untinted-programs
    python3 - "$output/gles$version" "$output/gles$version-general" <<'PY'
import json, sys
untinted, general = (json.load(open(f"{folder}/report.json")) for folder in sys.argv[1:])
drawn = set(untinted["untinted_program_kinds"])
expected = {" ".join(filter(None, (kind, weights)))
            for kind in ("", "PREMULTIPLIED", "PALETTE", "PALETTE SOLID", "PALETTE REPEAT", "PALETTE SOLID REPEAT",
                         "REPEAT", "PREMULTIPLIED REPEAT",
                         "REPEAT REPEAT_SEAMS", "PREMULTIPLIED REPEAT REPEAT_SEAMS")
            for weights in ("", "SOURCE_SCALE")}
assert expected <= drawn, f"Untinted programs that never drew: {expected - drawn}"
assert general["untinted_programs_refused"] > 0, "No untinted program was refused"
assert untinted["captures"] == general["captures"], "Untinted programs changed what was drawn"
PY
    # The output size (ADR 0100): Auto on a screen smaller than the game, a
    # refused request for a larger frame, a refused SET_GEOMETRY, and Full on
    # that small screen.
    scenario small-screen --screen 240x135
    scenario refused-growth --system-av-info reject
    scenario refused-geometry --set-geometry reject --screen 240x135
    scenario full-small-screen --output-size full --screen 240x135
    # The output quality (ADR 0101): each value changed while the game runs,
    # through a lost context and a controlled reset; a driver refusing the
    # larger scene image, by an incomplete framebuffer or out of memory,
    # which draws as Fast. On the 320x180 fixture Smooth and Sharp both
    # draw 320x180; the 640x360 platform scene, whose picture moves, gives
    # them two sizes, so switching between them makes a new image, and a
    # refused Sharp still lets Smooth draw larger.
    python3 scripts/tests/libretro_frontend.py \
        --core target/debug/libhost_conformance.so --content "$output/content/game.rge" \
        --gles "$version" --output "$output/gles$version-output-quality" \
        --output-scenario output-quality --screen 240x135
    for refusal in incomplete out-of-memory; do
        python3 scripts/tests/libretro_frontend.py \
            --core target/debug/libhost_conformance.so --content "$output/content/game.rge" \
            --gles "$version" --output "$output/gles$version-output-quality-$refusal" \
            --output-scenario output-quality --screen 240x135 \
            --refuse-offscreen-wider-than 240 --refuse-offscreen-with "$refusal"
    done
    python3 scripts/tests/libretro_frontend.py \
        --core target/debug/libplatform_scene.so --content "$output/content/game.rge" \
        --gles "$version" --output "$output/gles$version-output-quality-sizes" \
        --output-scenario output-quality --screen 240x136 --moving-picture
    python3 scripts/tests/libretro_frontend.py \
        --core target/debug/libplatform_scene.so --content "$output/content/game.rge" \
        --gles "$version" --output "$output/gles$version-output-quality-sharp-refused" \
        --output-scenario output-quality --screen 240x136 --moving-picture \
        --refuse-offscreen-wider-than 400 --refuse-offscreen-with out-of-memory
 done
frontend=()
if command -v retroarch >/dev/null 2>&1; then
    frontend=(retroarch)
elif command -v flatpak >/dev/null 2>&1 && flatpak info org.libretro.RetroArch >/dev/null 2>&1; then
    frontend=(flatpak run --filesystem="$repo_root":ro --filesystem="$output" org.libretro.RetroArch)
else
    echo "RetroArch is not installed; GLES harness completed, frontend runtime unavailable." >&2
    exit 1
fi
# Each leg names the core's renderer and checks that it is the one that drew
# (ADR 0095): left to the option's default, a frontend's saved options or the
# core's own fallback could pass for the renderer the leg is about.
gl_context_line='retro-game-engine GL context:'
for renderer in opengl software; do
    printf 'rge_renderer = "%s"\n' "$renderer" > "$output/core-options-$renderer.cfg"
    cat > "$output/retroarch-$renderer.cfg" <<CFG
video_driver = "gl"
video_fullscreen = "false"
audio_driver = "pulse"
config_save_on_exit = "false"
video_shader_enable = "false"
video_smooth = "false"
pause_nonactive = "false"
pause_on_disconnect = "false"
video_vsync = "false"
audio_sync = "false"
history_list_enable = "false"
global_core_options = "true"
core_options_path = "$output/core-options-$renderer.cfg"
CFG
    for example in host_conformance platform_scene; do
        run="$example-$renderer"
        # A screenshot left by an earlier run must not pass for this one.
        : > "$output/$run.png"
        timeout -k 3s 30s "${frontend[@]}" -v -c "$output/retroarch-$renderer.cfg" \
            -L "$repo_root/target/debug/lib${example}.so" "$output/content/game.rge" \
            --max-frames=180 --max-frames-ss --max-frames-ss-path="$output/$run.png" \
            > "$output/$run.log" 2>&1
        test -s "$output/$run.png"
        if rg -i 'panicked|retro-game-engine:.*(error|failed)|\[libretro ERROR\]' "$output/$run.log"; then
            echo "Core error in $output/$run.log" >&2
            exit 1
        fi
        if [[ "$renderer" == opengl ]]; then
            if ! rg -q "$gl_context_line" "$output/$run.log"; then
                echo "The OpenGL leg did not draw with OpenGL: $output/$run.log" >&2
                exit 1
            fi
        elif rg -q "$gl_context_line|SET_HW_RENDER" "$output/$run.log"; then
            echo "The CPU leg asked for or used a graphics context: $output/$run.log" >&2
            exit 1
        fi
    done
done
printf 'Libretro smoke passed; inspect screenshots and logs in %s\n' "$output"
