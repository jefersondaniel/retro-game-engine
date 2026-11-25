#!/usr/bin/env bash
set -uo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root" || exit 1

cargo_bin="${CARGO:-cargo}"
timeout_duration="${NATIVE_DESKTOP_SMOKE_TIMEOUT:-30s}"
allow_unavailable="${NATIVE_DESKTOP_SMOKE_ALLOW_UNAVAILABLE:-0}"
use_xvfb="${NATIVE_DESKTOP_SMOKE_USE_XVFB:-auto}"
capture_dir="${NATIVE_DESKTOP_SMOKE_CAPTURE_DIR:-/tmp}"
log_dir="${NATIVE_DESKTOP_SMOKE_LOG_DIR:-/tmp/retro-game-engine-native-smoke-logs}"
report_path="${NATIVE_DESKTOP_SMOKE_REPORT:-$log_dir/native_desktop_smoke_report.tsv}"
# What draws the visual captures: opengl (the default) or software, the CPU
# renderer (ADR 0095). Named, never left to the host's own choice: left on
# auto, a broken OpenGL setup would fall back to the CPU renderer and this
# script would pass without having drawn one frame with OpenGL.
smoke_renderer="${NATIVE_DESKTOP_SMOKE_RENDERER:-opengl}"
case "$smoke_renderer" in
    opengl|software)
        export RGE_RENDERER="$smoke_renderer"
        ;;
    *)
        echo "NATIVE_DESKTOP_SMOKE_RENDERER must be opengl or software; got '$smoke_renderer'." >&2
        exit 1
        ;;
esac

mkdir -p "$capture_dir" "$log_dir" || exit 1

# Optional cross target, for example x86_64-pc-windows-msvc. Windows targets
# built on another OS run every artifact under Wine, in a prefix under target/
# so the user's ~/.wine stays untouched; MSVC builds there use cargo-xwin's
# toolchain environment (clang-cl, lld-link, and the downloaded CRT and SDK).
smoke_target="${NATIVE_DESKTOP_SMOKE_TARGET:-}"
target_args=()
runner=()
if [[ -n "$smoke_target" ]]; then
    target_args=(--target "$smoke_target")
fi
case "$smoke_target:$(uname -s)" in
    *-pc-windows-*:MINGW*|*-pc-windows-*:MSYS*|*-pc-windows-*:CYGWIN*)
        ;;
    *-pc-windows-*)
        if ! command -v wine >/dev/null 2>&1; then
            echo "NATIVE_DESKTOP_SMOKE_TARGET=$smoke_target needs wine to run Windows artifacts." >&2
            exit 1
        fi
        runner=(wine)
        export WINEPREFIX="${WINEPREFIX:-$repo_root/target/wine-prefix}"
        export WINEDLLOVERRIDES="${WINEDLLOVERRIDES:-mscoree,mshtml=}"
        export WINEDEBUG="${WINEDEBUG:--all}"
        if [[ "$smoke_target" == *-msvc ]]; then
            if ! xwin_env="$(cargo xwin env --target "$smoke_target")"; then
                echo "NATIVE_DESKTOP_SMOKE_TARGET=$smoke_target needs cargo-xwin (cargo install --locked cargo-xwin)." >&2
                exit 1
            fi
            eval "$xwin_env"
        fi
        ;;
esac
printf 'surface\tstatus\tdetail\tlog\n' >"$report_path" || exit 1

visual_prefix=()
case "$use_xvfb" in
    auto)
        if command -v xvfb-run >/dev/null 2>&1; then
            visual_prefix=(xvfb-run -a)
        fi
        ;;
    1|true|yes)
        if ! command -v xvfb-run >/dev/null 2>&1; then
            echo "NATIVE_DESKTOP_SMOKE_USE_XVFB=$use_xvfb was requested, but xvfb-run is not installed." >&2
            exit 1
        fi
        visual_prefix=(xvfb-run -a)
        ;;
    0|false|no)
        ;;
    *)
        echo "NATIVE_DESKTOP_SMOKE_USE_XVFB must be auto, 1, or 0; got '$use_xvfb'." >&2
        exit 1
        ;;
esac

run_build_step() {
    local name="$1"
    local log="$2"
    shift 2

    echo "== $name =="
    "$@" >"$log" 2>&1
    local status=$?
    cat "$log"
    echo
    return "$status"
}

run_runtime_step() {
    local name="$1"
    local log="$2"
    shift 2

    echo "== $name =="
    if command -v timeout >/dev/null 2>&1; then
        timeout "$timeout_duration" "$@" >"$log" 2>&1
    else
        "$@" >"$log" 2>&1
    fi
    local status=$?
    cat "$log"
    echo
    return "$status"
}

# Read Cargo's compiler-artifact JSON structurally: diagnostics can contain the
# same field names, and dependencies can have targets with the requested name.
# Cargo serializes non-ASCII paths directly; reject unsupported JSON escapes
# rather than executing a path that was decoded incorrectly.
extract_artifact() {
    local log="$1" target="$2" kind="$3"
    local package="${artifact_package:-engine-native}"
    awk -v manifest="$repo_root/crates/$package/Cargo.toml" \
        -v wanted_target="$target" -v wanted_kind="$kind" '
        function quoted(    c, out) {
            out = ""
            while (++pos <= length($0)) {
                c = substr($0, pos, 1)
                if (c == "\"") return out
                if (c == "\\") {
                    c = substr($0, ++pos, 1)
                    if (c == "n") c = "\n"
                    else if (c == "r") c = "\r"
                    else if (c == "t") c = "\t"
                    else if (c != "\\" && c != "\"" && c != "/") invalid = 1
                }
                out = out c
            }
            invalid = 1
            return out
        }
        function value(path,    c, key, item, start) {
            while (substr($0, pos, 1) ~ /[[:space:]]/) pos++
            c = substr($0, pos, 1)
            if (c == "{") {
                pos++
                while (pos <= length($0)) {
                    while (substr($0, pos, 1) ~ /[[:space:],]/) pos++
                    if (substr($0, pos, 1) == "}") { pos++; return }
                    if (substr($0, pos, 1) != "\"") { invalid = 1; return }
                    key = quoted(); pos++
                    while (substr($0, pos, 1) ~ /[[:space:]]/) pos++
                    if (substr($0, pos++, 1) != ":") { invalid = 1; return }
                    value(path "." key)
                    if (invalid) return
                }
            } else if (c == "[") {
                pos++; item = 0
                while (pos <= length($0)) {
                    while (substr($0, pos, 1) ~ /[[:space:],]/) pos++
                    if (substr($0, pos, 1) == "]") { pos++; return }
                    value(path "." item++)
                    if (invalid) return
                }
            } else if (c == "\"") {
                fields[path] = quoted(); pos++
            } else {
                start = pos
                while (pos <= length($0) && substr($0, pos, 1) !~ /[[:space:],}\]]/) pos++
                if (pos == start) { invalid = 1; return }
                fields[path] = substr($0, start, pos - start)
            }
        }
        /^\{/ {
            delete fields
            pos = 1; invalid = 0
            value("")
            if (!invalid && fields[".reason"] == "compiler-artifact" &&
                fields[".manifest_path"] == manifest &&
                fields[".target.name"] == wanted_target &&
                fields[".target.kind.0"] == wanted_kind &&
                (wanted_kind != "lib" || fields[".profile.test"] == "true") &&
                fields[".executable"] != "" && fields[".executable"] != "null") {
                artifact = fields[".executable"]
                matches++
            }
        }
        END {
            if (matches == 1) print artifact
            else exit 1
        }
    ' "$log"
}

build_artifact() {
    local target="$1" kind="$2" log="$3"
    shift 3
    if ! run_build_step "build native smoke: $target" "$log" "$@"; then
        return 1
    fi
    if ! built_artifact="$(extract_artifact "$log" "$target" "$kind")" || \
        [[ ! -x "$built_artifact" ]]; then
        echo "Expected exactly one executable Cargo artifact for ${artifact_package:-engine-native} $kind $target." | tee -a "$log"
        return 1
    fi
}

run_native_example() {
    local name="$1" log="$2" target="$3"
    shift 3
    example_build_failed=0
    if ! build_artifact "$target" example "$log.build" \
        "$cargo_bin" build ${target_args[@]+"${target_args[@]}"} -p engine-native --features smoke --example "$target" --message-format=json; then
        printf 'native smoke example build or artifact selection failed; see %s\n' "$log.build" >"$log"
        example_build_failed=1
        return 1
    fi
    run_runtime_step "$name" "$log" "$@" ${runner[@]+"${runner[@]}"} "$built_artifact"
}

record_result() {
    local surface="$1"
    local status="$2"
    local detail="$3"
    local log="$4"

    printf '%s\t%s\t%s\t%s\n' "$surface" "$status" "$detail" "$log" >>"$report_path"
}

native_example_packages() {
    local manifest package native
    for manifest in examples/*/Cargo.toml; do
        package="$(awk -F '"' '/^name = / { print $2; exit }' "$manifest")"
        native="$(awk '
            /^\[package\.metadata\.example\]/ { in_metadata = 1; next }
            /^\[/ { in_metadata = 0 }
            in_metadata && /^native = true/ { print "true"; exit }
        ' "$manifest")"
        if [[ -n "$package" && "$native" == "true" ]]; then
            printf '%s\n' "$package"
        fi
    done
}

display_unavailable() {
    local log="$1"
    if grep -Eiq \
        'native desktop event loop creation failed|native window/OpenGL startup failed|native CPU renderer startup failed|Run native desktop games inside a graphical desktop session' \
        "$log"; then
        return 0
    fi
    grep -Eiq \
        'Could not find wayland compositor|Failed to initialize any backend|no available video device|could not connect to display|XOpenDisplay|nodrv_CreateWindow' \
        "$log"
}

audio_unavailable() {
    local log="$1"
    grep -Fq 'native audio smoke real-device output not available:' "$log"
}

capture_written() {
    local capture="$1"
    [[ -s "$capture" ]]
}

prepare_capture() {
    local capture="$1"
    rm -f "$capture"
}

record_visual_result() {
    local surface="$1"
    local capture="$2"
    local log="$3"
    local command_status="$4"
    local failure_detail="$5"

    if (( command_status == 0 )) && capture_written "$capture"; then
        record_result "$surface" "tested" "captured $capture" "$log"
    elif (( command_status == 0 )); then
        record_result "$surface" "failed" "visual capture file missing or empty: $capture" "$log"
        failed=1
    elif (( example_build_failed )); then
        record_result "$surface" "failed" "native smoke example build or artifact selection failed" "$log.build"
        failed=1
    elif (( command_status == 124 )); then
        record_result "$surface" "failed" "runtime timed out after $timeout_duration" "$log"
        failed=1
    elif display_unavailable "$log"; then
        record_result "$surface" "not_available" "display unavailable" "$log"
        unavailable=1
    else
        record_result "$surface" "failed" "$failure_detail" "$log"
        failed=1
    fi
}

failed=0
unavailable=0

example_count=0
while IFS= read -r package; do
    (( example_count += 1 ))
    example_log="$log_dir/check_${package}.log"
    run_build_step \
        "native launcher check: $package" \
        "$example_log" \
        "$cargo_bin" check ${target_args[@]+"${target_args[@]}"} -p "$package" --features native
    example_status=$?
    if (( example_status == 0 )); then
        record_result "example:$package" "checked" "native feature launcher compiles" "$example_log"
    else
        record_result "example:$package" "failed" "native feature launcher check failed" "$example_log"
        failed=1
    fi
done < <(native_example_packages)

if (( example_count == 0 )); then
    echo "No native-supported examples were discovered under examples/*/Cargo.toml." >&2
    record_result "examples" "failed" "no native-supported examples discovered" ""
    failed=1
fi

test_build_log="$log_dir/native_test_build.log"
test_artifact=""
if build_artifact engine_native lib "$test_build_log" \
    "$cargo_bin" test ${target_args[@]+"${target_args[@]}"} -p engine-native --features smoke --lib --no-run --message-format=json; then
    test_artifact="$built_artifact"
fi

audio_test_build_log="$log_dir/shared_audio_test_build.log"
audio_test_artifact=""
if artifact_package=engine-audio build_artifact engine_audio lib "$audio_test_build_log" \
    "$cargo_bin" test ${target_args[@]+"${target_args[@]}"} -p engine-audio --lib --no-run --message-format=json; then
    audio_test_artifact="$built_artifact"
fi

run_native_test_filter() {
    local surface="$1"
    local detail="$2"
    local filter="$3"
    local log="$4"
    local artifact="$test_artifact" build_log="$test_build_log"
    if [[ "${5:-engine-native}" == "engine-audio" ]]; then
        artifact="$audio_test_artifact"
        build_log="$audio_test_build_log"
    fi

    if [[ -z "$artifact" ]]; then
        record_result "$surface" "failed" "smoke test build or artifact selection failed" "$build_log"
        failed=1
        return
    fi
    run_runtime_step \
        "$surface" \
        "$log" \
        ${runner[@]+"${runner[@]}"} "$artifact" "$filter"
    local test_status=$?
    if (( test_status == 0 )) && grep -Eq "test result: ok\. [1-9][0-9]* passed" "$log"; then
        record_result "$surface" "checked" "$detail" "$log"
    elif (( test_status == 124 )); then
        record_result "$surface" "failed" "runtime timed out after $timeout_duration" "$log"
        failed=1
    else
        record_result "$surface" "failed" "$detail failed" "$log"
        failed=1
    fi
}

run_native_test_filter \
    "input:keyboard-pointer-controller" \
    "keyboard, pointer, controller, focus, and aggregation tests pass" \
    "input" \
    "$log_dir/input_checks.log"

run_native_test_filter \
    "loader:filesystem-diagnostics" \
    "filesystem path validation and missing-asset diagnostics tests pass" \
    "loader" \
    "$log_dir/loader_checks.log"

run_native_test_filter \
    "runtime:lifecycle-host-effects" \
    "dt clamp/reset, display diagnostics, audio buffer, and host-effect tests pass" \
    "runtime" \
    "$log_dir/runtime_checks.log"

run_native_test_filter \
    "audio:fake-callback-bridge" \
    "generated PCM reaches deterministic fake output callback bridge" \
    "backend_fill_reaches_fake_output_callback_with_non_zero_samples" \
    "$log_dir/audio_fake_callback_bridge.log"

run_native_test_filter \
    "audio:fixture-routes" \
    "WAV/OGG/MP3 fixture routes each install/play through shared mixing" \
    "committed_audio_fixture_routes_install_play_and_reach_mixed_samples" \
    "$log_dir/audio_fixture_routes.log" engine-audio

run_native_test_filter \
    "audio:shared-platform-scene-controls" \
    "shared platform-scene controls reach the native shared mixer" \
    "shared_platform_scene_audio_controls_reach_software_mixed_samples" \
    "$log_dir/audio_shared_platform_scene.log" engine-audio

clear_log="$log_dir/clear_color_smoke.log"
clear_capture="$capture_dir/retro-game-engine-native-smoke.ppm"
prepare_capture "$clear_capture"
run_native_example \
    "native clear-color visual capture" \
    "$clear_log" \
    clear_color_smoke \
    env NATIVE_SMOKE_CAPTURE="$clear_capture" \
    ${visual_prefix[@]+"${visual_prefix[@]}"}
clear_status=$?
record_visual_result "visual:clear-color" "$clear_capture" "$clear_log" "$clear_status" "visual capture failed"

textured_log="$log_dir/textured_smoke.log"
textured_capture="$capture_dir/retro-game-engine-native-textured-smoke.ppm"
prepare_capture "$textured_capture"
run_native_example \
    "native textured visual capture" \
    "$textured_log" \
    textured_smoke \
    env NATIVE_TEXTURED_SMOKE_CAPTURE="$textured_capture" \
    ${visual_prefix[@]+"${visual_prefix[@]}"}
textured_status=$?
record_visual_result "visual:textured" "$textured_capture" "$textured_log" "$textured_status" "visual capture failed"

visual_feature_log="$log_dir/visual_feature_smoke.log"
visual_feature_capture="$capture_dir/retro-game-engine-native-visual-feature-smoke.ppm"
prepare_capture "$visual_feature_capture"
run_native_example \
    "native retained-renderer visual feature capture" \
    "$visual_feature_log" \
    visual_feature_smoke \
    env NATIVE_VISUAL_FEATURE_SMOKE_CAPTURE="$visual_feature_capture" \
    ${visual_prefix[@]+"${visual_prefix[@]}"}
visual_feature_status=$?
record_visual_result "visual:retained-renderer-features" "$visual_feature_capture" "$visual_feature_log" "$visual_feature_status" "visual feature capture failed"

# ClearMode (ADR 0060): one process per case, as each runs its own event loop.
for retained_resolution in output logical-capped; do
    for retained_case in never always never-after-always always-after-never never-always-never \
        never-after-always-kept translucent translucent-repeated translucent-unrepeated \
        present-color present-color-kept present-color-undone always-held always-held-kept; do
        retained_name="$retained_resolution-$retained_case"
        retained_log="$log_dir/retained_frame_smoke_$retained_name.log"
        retained_capture="$capture_dir/retro-game-engine-native-retained-frame-$retained_name.ppm"
        prepare_capture "$retained_capture"
        run_native_example \
            "native retained-frame capture: $retained_name" \
            "$retained_log" \
            retained_frame_smoke \
            env NATIVE_RETAINED_FRAME_SMOKE_CASE="$retained_resolution:$retained_case" \
            NATIVE_RETAINED_FRAME_SMOKE_CAPTURE="$retained_capture" \
            ${visual_prefix[@]+"${visual_prefix[@]}"}
        retained_status=$?
        record_visual_result "visual:retained-frame-$retained_name" "$retained_capture" "$retained_log" "$retained_status" "retained-frame pixels did not match the clear mode"
    done
done

shared_clear_log="$log_dir/shared_clear_color_smoke.log"
shared_clear_capture="$capture_dir/retro-game-engine-native-shared-clear-color-smoke.ppm"
prepare_capture "$shared_clear_capture"
run_native_example \
    "native shared clear-color example capture" \
    "$shared_clear_log" \
    shared_clear_color_smoke \
    env NATIVE_SHARED_CLEAR_COLOR_SMOKE_CAPTURE="$shared_clear_capture" \
    ${visual_prefix[@]+"${visual_prefix[@]}"}
shared_clear_status=$?
record_visual_result "visual:shared-clear-color-example" "$shared_clear_capture" "$shared_clear_log" "$shared_clear_status" "shared clear-color example capture failed"

shared_mesh_log="$log_dir/shared_mesh_basics_smoke.log"
shared_mesh_capture="$capture_dir/retro-game-engine-native-shared-mesh-basics-smoke.ppm"
prepare_capture "$shared_mesh_capture"
run_native_example \
    "native shared mesh-basics example capture" \
    "$shared_mesh_log" \
    shared_mesh_basics_smoke \
    env NATIVE_SHARED_MESH_BASICS_SMOKE_CAPTURE="$shared_mesh_capture" \
    ${visual_prefix[@]+"${visual_prefix[@]}"}
shared_mesh_status=$?
record_visual_result "visual:shared-mesh-basics-example" "$shared_mesh_capture" "$shared_mesh_log" "$shared_mesh_status" "shared mesh-basics example capture failed"

shared_platform_log="$log_dir/shared_platform_scene_smoke.log"
shared_platform_capture="$capture_dir/retro-game-engine-native-shared-platform-scene-smoke.ppm"
prepare_capture "$shared_platform_capture"
run_native_example \
    "native shared platform-scene example capture" \
    "$shared_platform_log" \
    shared_platform_scene_smoke \
    env NATIVE_SHARED_PLATFORM_SCENE_SMOKE_CAPTURE="$shared_platform_capture" \
    ${visual_prefix[@]+"${visual_prefix[@]}"}
shared_platform_status=$?
record_visual_result "visual:shared-platform-scene-example" "$shared_platform_capture" "$shared_platform_log" "$shared_platform_status" "shared platform-scene example capture failed"

audio_log="$log_dir/audio_smoke.log"
run_native_example \
    "native audio callback smoke" \
    "$audio_log" \
    audio_smoke
audio_status=$?
if (( example_build_failed )); then
    record_result "audio:callback" "failed" "native smoke example build or artifact selection failed" "$audio_log.build"
    failed=1
elif (( audio_status == 124 )); then
    record_result "audio:callback" "failed" "runtime timed out after $timeout_duration" "$audio_log"
    failed=1
elif audio_unavailable "$audio_log"; then
    record_result "audio:callback" "not_available" "real output device unavailable" "$audio_log"
    unavailable=1
elif (( audio_status != 0 )); then
    record_result "audio:callback" "failed" "audio smoke command failed" "$audio_log"
    failed=1
else
    record_result "audio:callback" "tested" "real output callback observed non-zero samples" "$audio_log"
fi

if (( failed == 0 && unavailable == 0 )); then
    echo "Native desktop smoke passed. Captures: $clear_capture, $textured_capture, $visual_feature_capture, $shared_clear_capture, $shared_mesh_capture, $shared_platform_capture"
    echo "Verification report: $report_path"
    exit 0
fi

if (( failed == 0 && unavailable != 0 && allow_unavailable == 1 )); then
    echo "Native desktop smoke completed with unavailable real-device/runtime surfaces."
    echo "This is useful diagnostic coverage, but it is not production proof."
    echo "Verification report: $report_path"
    exit 0
fi

if (( unavailable != 0 )); then
    echo "Native desktop smoke could not prove production runtime behavior because a display or audio device was unavailable." >&2
fi
if (( failed != 0 )); then
    echo "Native desktop smoke failed. Logs are in $log_dir." >&2
fi
echo "Verification report: $report_path" >&2
exit 1
