#!/usr/bin/env bash
set -uo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root" || exit 1

cargo_bin="${CARGO:-cargo}"
timeout_duration="${PRODUCTION_DESKTOP_VERIFY_TIMEOUT:-120s}"
allow_unavailable="${PRODUCTION_DESKTOP_VERIFY_ALLOW_UNAVAILABLE:-0}"
log_dir="${PRODUCTION_DESKTOP_VERIFY_LOG_DIR:-/tmp/retro-game-engine-production-desktop-logs}"
report_path="${PRODUCTION_DESKTOP_VERIFY_REPORT:-$log_dir/production_desktop_report.tsv}"
native_log_dir="${PRODUCTION_DESKTOP_NATIVE_SMOKE_LOG_DIR:-$log_dir/native_desktop_smoke}"
native_capture_dir="${PRODUCTION_DESKTOP_NATIVE_SMOKE_CAPTURE_DIR:-$log_dir/native_desktop_captures}"
native_report="${PRODUCTION_DESKTOP_NATIVE_SMOKE_REPORT:-$native_log_dir/native_desktop_smoke_report.tsv}"

mkdir -p "$log_dir" "$native_log_dir" "$native_capture_dir" || exit 1
printf 'surface\tstatus\tdetail\tlog\n' >"$report_path" || exit 1

failed=0
unavailable=0

run_step() {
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

record_result() {
    local surface="$1"
    local status="$2"
    local detail="$3"
    local log="$4"

    printf '%s\t%s\t%s\t%s\n' "$surface" "$status" "$detail" "$log" >>"$report_path"
}

mark_failed() {
    failed=1
}

mark_unavailable() {
    unavailable=1
}

run_required_step() {
    local surface="$1"
    local detail="$2"
    local log="$3"
    shift 3

    run_step "$surface" "$log" "$@"
    local status=$?
    if (( status == 0 )); then
        record_result "$surface" "checked" "$detail" "$log"
    else
        record_result "$surface" "failed" "$detail failed" "$log"
        mark_failed
    fi
}

run_source_check() {
    local surface="$1"
    local detail="$2"
    local log="$3"
    local script="$4"

    run_step "$surface" "$log" bash -c "$script"
    local status=$?
    if (( status == 0 )); then
        record_result "$surface" "checked" "$detail" "$log"
    else
        record_result "$surface" "failed" "$detail failed" "$log"
        mark_failed
    fi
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

native_smoke_report_contains_surface() {
    local report="$1"
    local surface="$2"
    awk -F '\t' -v surface="$surface" '
        NR > 1 && $1 == surface { found = 1 }
        END { exit found ? 0 : 1 }
    ' "$report"
}

native_smoke_report_status_allowed() {
    local report="$1"
    local surface="$2"
    shift 2
    local status allowed
    status="$(awk -F '\t' -v surface="$surface" '
        NR > 1 && $1 == surface { print $2; found = 1; exit }
        END { if (!found) exit 1 }
    ' "$report")" || return 1
    for allowed in "$@"; do
        if [[ "$status" == "$allowed" ]]; then
            return 0
        fi
    done
    echo "native smoke report surface $surface has status $status; expected one of: $*" >&2
    return 1
}

native_smoke_report_complete() {
    local report="$1"
    local missing=0
    local package surface expected_examples actual_examples
    local required_checked_surfaces=(
        "input:keyboard-pointer-controller"
        "loader:filesystem-diagnostics"
        "runtime:lifecycle-host-effects"
        "audio:fake-callback-bridge"
        "audio:fixture-routes"
        "audio:shared-platform-scene-controls"
    )
    local required_visual_surfaces=(
        "visual:clear-color"
        "visual:textured"
        "visual:retained-renderer-features"
        "visual:shared-clear-color-example"
        "visual:shared-mesh-basics-example"
        "visual:shared-platform-scene-example"
    )

    while IFS= read -r package; do
        surface="example:$package"
        if ! native_smoke_report_contains_surface "$report" "$surface"; then
            echo "native smoke report missing required surface: $surface" >&2
            missing=1
        fi
        if ! native_smoke_report_status_allowed "$report" "$surface" "checked"; then
            missing=1
        fi
    done < <(native_example_packages)

    for surface in "${required_checked_surfaces[@]}"; do
        if ! native_smoke_report_contains_surface "$report" "$surface"; then
            echo "native smoke report missing required surface: $surface" >&2
            missing=1
        fi
        if ! native_smoke_report_status_allowed "$report" "$surface" "checked"; then
            missing=1
        fi
    done

    for surface in "${required_visual_surfaces[@]}"; do
        if ! native_smoke_report_contains_surface "$report" "$surface"; then
            echo "native smoke report missing required surface: $surface" >&2
            missing=1
        fi
        if ! native_smoke_report_status_allowed "$report" "$surface" "tested" "not_available"; then
            missing=1
        fi
    done

    surface="audio:callback"
    if ! native_smoke_report_contains_surface "$report" "$surface"; then
        echo "native smoke report missing required surface: $surface" >&2
        missing=1
    fi
    if ! native_smoke_report_status_allowed "$report" "$surface" "tested" "not_available"; then
        missing=1
    fi

    expected_examples="$(native_example_packages | wc -l | tr -d ' ')"
    actual_examples="$(awk -F '\t' 'NR > 1 && $1 ~ /^example:/ { count++ } END { print count + 0 }' "$report")"
    if [[ "$actual_examples" != "$expected_examples" ]]; then
        echo "native smoke report has $actual_examples example row(s), expected $expected_examples" >&2
        missing=1
    fi

    return "$missing"
}

run_required_step \
    "workspace:all-features" \
    "workspace compiles with all features" \
    "$log_dir/workspace_all_features.log" \
    "$cargo_bin" check --workspace --all-features

run_required_step \
    "workspace:tests" \
    "full workspace test suite passes" \
    "$log_dir/workspace_tests.log" \
    "$cargo_bin" test --workspace

native_log="$log_dir/native_desktop_smoke.log"
run_step \
    "native:desktop-smoke" \
    "$native_log" \
    env \
        NATIVE_DESKTOP_SMOKE_LOG_DIR="$native_log_dir" \
        NATIVE_DESKTOP_SMOKE_CAPTURE_DIR="$native_capture_dir" \
        NATIVE_DESKTOP_SMOKE_REPORT="$native_report" \
    ./scripts/smoke_native_desktop.sh
native_status=$?
native_completeness_log="$log_dir/native_desktop_smoke_completeness.log"
native_report_complete=1
if [[ -f "$native_report" ]]; then
    if native_smoke_report_complete "$native_report" >"$native_completeness_log" 2>&1; then
        native_report_complete=0
    fi
else
    echo "native smoke report was not written: $native_report" >"$native_completeness_log"
fi
if (( native_report_complete != 0 )); then
    record_result \
        "native:desktop-smoke" \
        "failed" \
        "native desktop smoke report was incomplete" \
        "$native_completeness_log"
    mark_failed
elif (( native_status == 0 )); then
    record_result \
        "native:desktop-smoke" \
        "tested" \
        "native examples, deterministic checks, visual capture, and real audio callback passed" \
        "$native_report"
else
    if [[ -f "$native_report" ]] && grep -q $'\tnot_available\t' "$native_report" && ! grep -q $'\tfailed\t' "$native_report"; then
        record_result \
            "native:desktop-smoke" \
            "not_available" \
            "native smoke checks ran, but real display or audio callback proof was unavailable" \
            "$native_report"
        mark_unavailable
    else
        record_result \
            "native:desktop-smoke" \
            "failed" \
            "native desktop smoke gate failed" \
            "$native_report"
        mark_failed
    fi
fi

run_source_check \
    "source:production-verifier-evidence-isolation" \
    "production verifier keeps nested native smoke reports, logs, and captures under the run log directory" \
    "$log_dir/source_production_verifier_evidence_isolation.log" \
    '
set -euo pipefail
rg -n "PRODUCTION_DESKTOP_NATIVE_SMOKE_LOG_DIR" scripts/verify_production_desktop.sh
rg -n "native_desktop_smoke" scripts/verify_production_desktop.sh
rg -n "PRODUCTION_DESKTOP_NATIVE_SMOKE_CAPTURE_DIR" scripts/verify_production_desktop.sh
rg -n "native_desktop_captures" scripts/verify_production_desktop.sh
rg -n "PRODUCTION_DESKTOP_NATIVE_SMOKE_REPORT" scripts/verify_production_desktop.sh
rg -n "native_desktop_smoke_report.tsv" scripts/verify_production_desktop.sh
rg -n "mkdir -p .*native_log_dir.*native_capture_dir" scripts/verify_production_desktop.sh
rg -n "NATIVE_DESKTOP_SMOKE_LOG_DIR=" scripts/verify_production_desktop.sh
rg -n "NATIVE_DESKTOP_SMOKE_CAPTURE_DIR=" scripts/verify_production_desktop.sh
rg -n "NATIVE_DESKTOP_SMOKE_REPORT=" scripts/verify_production_desktop.sh
rg -n "native_smoke_report_complete\\(\\)" scripts/verify_production_desktop.sh
rg -n "native_smoke_report_contains_surface\\(\\)" scripts/verify_production_desktop.sh
rg -n "native_smoke_report_status_allowed\\(\\)" scripts/verify_production_desktop.sh
rg -n "required_checked_surfaces=" scripts/verify_production_desktop.sh
rg -n "required_visual_surfaces=" scripts/verify_production_desktop.sh
rg -n "native_smoke_report_status_allowed .*checked" scripts/verify_production_desktop.sh
rg -n "native_smoke_report_status_allowed .*tested.*not_available" scripts/verify_production_desktop.sh
rg -n "native_completeness_log=" scripts/verify_production_desktop.sh
rg -n "native desktop smoke report was incomplete" scripts/verify_production_desktop.sh
rg -n "input:keyboard-pointer-controller" scripts/verify_production_desktop.sh
rg -n "audio:shared-platform-scene-controls" scripts/verify_production_desktop.sh
rg -n "visual:shared-mesh-basics-example" scripts/verify_production_desktop.sh
rg -n "visual:shared-platform-scene-example" scripts/verify_production_desktop.sh
rg -n "audio:callback" scripts/verify_production_desktop.sh
rg -n "actual_examples=.*example:" scripts/verify_production_desktop.sh
'

run_source_check \
    "source:native-visual-capture-artifacts" \
    "native visual smoke only reports tested captures when the PPM artifact exists and is non-empty" \
    "$log_dir/source_native_visual_capture_artifacts.log" \
    '
set -euo pipefail
rg -n "capture_written\\(\\)" scripts/smoke_native_desktop.sh
rg -n "local capture=" scripts/smoke_native_desktop.sh
rg -n "\\[\\[ -s" scripts/smoke_native_desktop.sh
rg -n "prepare_capture\\(\\)" scripts/smoke_native_desktop.sh
rg -n "rm -f" scripts/smoke_native_desktop.sh
rg -n "record_visual_result\\(\\)" scripts/smoke_native_desktop.sh
rg -n "command_status == 0 .*capture_written" scripts/smoke_native_desktop.sh
visual_result_count=$(rg -c "^record_visual_result \"visual:" scripts/smoke_native_desktop.sh)
if (( visual_result_count != 6 )); then
    echo "expected six visual smoke fixtures to use record_visual_result, found $visual_result_count" >&2
    exit 1
fi
prepare_capture_count=$(rg -c "^prepare_capture \"" scripts/smoke_native_desktop.sh)
if (( prepare_capture_count != 6 )); then
    echo "expected six visual smoke fixtures to clear stale capture artifacts, found $prepare_capture_count" >&2
    exit 1
fi
rg -n "visual capture file missing or empty" scripts/smoke_native_desktop.sh
rg -n "shared_platform_capture" scripts/smoke_native_desktop.sh
rg -n "shared_platform_scene_smoke" scripts/smoke_native_desktop.sh
'

run_source_check \
    "source:native-smoke-unavailable-classification" \
    "native smoke only marks display unavailable for desktop startup/display failures and keeps other visual errors hard-failing" \
    "$log_dir/source_native_smoke_unavailable_classification.log" \
    '
set -euo pipefail
rg -n "display_unavailable\\(\\)" scripts/smoke_native_desktop.sh
rg -n "audio_unavailable\\(\\)" scripts/smoke_native_desktop.sh
rg -n "native desktop event loop creation failed" scripts/smoke_native_desktop.sh
rg -n "native desktop window/OpenGL startup failed" scripts/smoke_native_desktop.sh
rg -n "Run native desktop games inside a graphical desktop session" scripts/smoke_native_desktop.sh
rg -n "Could not find wayland compositor" scripts/smoke_native_desktop.sh
rg -n -F "record_result \"\$surface\" \"not_available\" \"display unavailable\"" scripts/smoke_native_desktop.sh
rg -n -F "record_result \"audio:callback\" \"not_available\" \"real output device unavailable\"" scripts/smoke_native_desktop.sh
rg -n -F "record_result \"\$surface\" \"failed\" \"\$failure_detail\"" scripts/smoke_native_desktop.sh
rg -n -U "if audio_unavailable \"\\\$audio_log\"; then\\n[[:space:]]*record_result \"audio:callback\" \"not_available\" \"real output device unavailable\" \"\\\$audio_log\"\\n[[:space:]]*unavailable=1\\n[[:space:]]*elif \\(\\( audio_status != 0 \\)\\)" scripts/smoke_native_desktop.sh
if rg -n "display environment" scripts/smoke_native_desktop.sh; then
    echo "display-unavailable classification must not use a broad display-environment substring" >&2
    exit 1
fi
'

run_required_step \
    "wasm:workspace-check" \
    "wasm workspace compile check passes" \
    "$log_dir/wasm_workspace_check.log" \
    "$cargo_bin" check --target wasm32-unknown-unknown --workspace

run_required_step \
    "libretro:clear-color-check" \
    "representative libretro example compiles" \
    "$log_dir/libretro_clear_color_check.log" \
    "$cargo_bin" check -p clear-color --features libretro

libretro_tree_log="$log_dir/libretro_dependency_tree.log"
run_step \
    "libretro:dependency-isolation" \
    "$libretro_tree_log" \
    "$cargo_bin" tree -p clear-color --features libretro
libretro_tree_status=$?
if (( libretro_tree_status != 0 )); then
    record_result "libretro:dependency-isolation" "failed" "libretro dependency tree failed" "$libretro_tree_log"
    mark_failed
elif grep -Eq 'engine-native|cpal|gilrs|winit|glutin|glutin-winit' "$libretro_tree_log"; then
    record_result "libretro:dependency-isolation" "failed" "desktop-only dependencies leaked into libretro tree" "$libretro_tree_log"
    mark_failed
else
    record_result "libretro:dependency-isolation" "checked" "libretro tree excludes engine-native and desktop-only dependencies" "$libretro_tree_log"
fi

wasm_tree_log="$log_dir/wasm_dependency_tree.log"
run_step \
    "wasm:dependency-isolation" \
    "$wasm_tree_log" \
    "$cargo_bin" tree --target wasm32-unknown-unknown -p clear-color
wasm_tree_status=$?
if (( wasm_tree_status != 0 )); then
    record_result "wasm:dependency-isolation" "failed" "wasm dependency tree failed" "$wasm_tree_log"
    mark_failed
elif grep -Eq 'engine-native|cpal|gilrs|winit|glutin|glutin-winit' "$wasm_tree_log"; then
    record_result "wasm:dependency-isolation" "failed" "desktop-only dependencies leaked into wasm tree" "$wasm_tree_log"
    mark_failed
else
    record_result "wasm:dependency-isolation" "checked" "wasm tree excludes engine-native and desktop-only dependencies" "$wasm_tree_log"
fi

run_source_check \
    "source:engine-facade-platform-routing" \
    "engine facade routes native, mobile, wasm, and libretro through target-gated host runners" \
    "$log_dir/source_engine_facade_platform_routing.log" \
    '
set -euo pipefail
rg -n "pub use engine_mobile as __engine_mobile" crates/engine/src/lib.rs
rg -n "pub use engine_native as __engine_native" crates/engine/src/lib.rs
rg -n "pub use engine_wasm as __engine_wasm" crates/engine/src/lib.rs
rg -n "pub use engine_libretro as __engine_libretro" crates/engine/src/lib.rs
rg -n -F "\$crate::__engine_mobile::export_app!(\$game)" crates/engine/src/lib.rs
rg -n -F "\$crate::__engine_native::run::<\$game>()" crates/engine/src/lib.rs
rg -n -F "desktop launch requires the local" crates/engine/src/lib.rs
rg -n "any\\(target_os = \"android\", target_os = \"ios\"\\)" crates/engine/src/lib.rs
'

run_source_check \
    "source:desktop-user-docs" \
    "root README documents native desktop launch, real-audio expectations, and strict production verification" \
    "$log_dir/source_desktop_user_docs.log" \
    '
set -euo pipefail
rg -n "## Desktop Quick Start" README.md
rg -n -F "engine::run!(MyGame)" README.md
rg -n "cargo run -p clear-color --features native" README.md
rg -n "operating system output device" README.md
rg -n "does not fall back to silent playback" README.md
rg -n "smoke-only silent backend" README.md
rg -n "## Desktop Verification" README.md
rg -n "./scripts/verify_production_desktop.sh" README.md
rg -n "strict by default" README.md
rg -n "PRODUCTION_DESKTOP_VERIFY_ALLOW_UNAVAILABLE=1" README.md
rg -n "examples/README.md" README.md
if rg -n "manual smoke testing as proof|silent playback fallback|desktop TODO|native TODO|compile-only desktop" README.md; then
    echo "root README contains stale or misleading desktop production wording" >&2
    exit 1
fi
'

run_source_check \
    "source:native-audio-demo-docs" \
    "generated example pages document native audio controls and shared smoke coverage remains wired" \
    "$log_dir/source_native_audio_demo_docs.log" \
    '
set -euo pipefail
rg -n "cargo run -p platform-scene --features native" docs/content/examples/platform-scene.md
rg -n "Space jumps" docs/content/examples/platform-scene.md
rg -n "pauses or resumes" docs/content/examples/platform-scene.md
rg -n "Collect the gem" docs/content/examples/platform-scene.md
rg -n "cargo run -p bouncing-sprite --features native" docs/content/examples/bouncing-sprite.md
rg -n "platform-scene = \\{ path = \"../../examples/platform-scene\" \\}" crates/engine-native/Cargo.toml
rg -n "shared platform-scene example" crates/engine-native/examples/shared_platform_scene_smoke.rs
rg -n "NATIVE_SHARED_PLATFORM_SCENE_SMOKE_CAPTURE" crates/engine-native/examples/shared_platform_scene_smoke.rs
rg -n "platform_scene::PlatformScene" crates/engine-native/examples/shared_platform_scene_smoke.rs
rg -n "shared_platform_scene_audio_controls_reach_software_mixed_samples" crates/engine-audio/src/audio/tests.rs scripts/smoke_native_desktop.sh
rg -n "audio:shared-platform-scene-controls" scripts/smoke_native_desktop.sh scripts/verify_production_desktop.sh
rg -n "shared platform-scene controls reach the native shared mixer" scripts/smoke_native_desktop.sh
'

run_source_check \
    "source:desktop-dependency-containment" \
    "desktop-only dependencies are contained in target-gated engine-native sections" \
    "$log_dir/source_desktop_dependency_containment.log" \
    '
set -euo pipefail
for manifest in crates/engine-core/Cargo.toml crates/engine-gl/Cargo.toml crates/engine/Cargo.toml; do
    if rg -n "^(cpal|gilrs|winit|glutin|glutin-winit|raw-window-handle|lewton|symphonia|ringbuf)\\b" "$manifest"; then
        echo "desktop-only dependency found in $manifest" >&2
        exit 1
    fi
done
target_line=$(rg -n -F "[target.'\''cfg(all(not(target_arch = \"wasm32\"), not(target_os = \"android\"), not(target_os = \"ios\")))'\''.dependencies]" crates/engine-native/Cargo.toml | cut -d: -f1)
while IFS=: read -r line _; do
    if (( line <= target_line )); then
        echo "desktop dependency outside target-gated section on line $line" >&2
        exit 1
    fi
done < <(rg -n "^(cpal|gilrs|winit|glutin|glutin-winit|raw-window-handle|lewton|symphonia|ringbuf)\\b" crates/engine-native/Cargo.toml)
rg -n "^(cpal|gilrs|winit|glutin|glutin-winit|raw-window-handle|lewton|symphonia|ringbuf)\\b" crates/engine-native/Cargo.toml
'

run_source_check \
    "source:native-audio-production-path" \
    "normal native runtime uses real audio, reports actionable startup failures, and keeps silent audio smoke-only" \
    "$log_dir/source_native_audio_production_path.log" \
    '
set -euo pipefail
rg -n "pub\\(crate\\) fn run<G: Game>\\(\\) -> anyhow::Result<\\(\\)>" crates/engine-native/src/desktop/runtime.rs
rg -n "run_with_options::<G>\\(RuntimeOptions::default\\(\\)\\)" crates/engine-native/src/desktop/runtime.rs
rg -n "#\\[default\\]" crates/engine-native/src/desktop/runtime.rs
rg -n "RealDevice" crates/engine-native/src/desktop/runtime.rs
rg -n "SoftwareAudioBackend::new\\(audio_config\\)" crates/engine-native/src/desktop/runtime.rs
rg -n "NativeAudioOutput::new" crates/engine-native/src/desktop/runtime.rs
rg -n -F "output.push_samples(&self.audio_output_buffer)" crates/engine-native/src/desktop/runtime.rs
rg -n "output_reader_aggregates_device_and_decoder_failures" crates/engine-native/src/desktop/audio/output.rs
rg -n "oversized_fill_preserves_stereo_continuity_without_scratch_growth" crates/engine-audio/src/audio/mix_output_tests.rs
if rg -n "^(cpal|ringbuf|gilrs|winit|glutin)" crates/engine-audio/Cargo.toml; then
    echo "shared mixer depends on device or window transport" >&2
    exit 1
fi
rg -n "diagnostics_reader\\(\\)" crates/engine-native/src/desktop/audio/mod.rs crates/engine-native/src/desktop/audio/output.rs crates/engine-native/src/desktop/runtime.rs
rg -n "NativeAudioDiagnosticsReader" crates/engine-native/src/desktop/audio/mod.rs crates/engine-native/src/desktop/audio/output.rs crates/engine-native/src/desktop/runtime.rs
rg -n "audio_output_diagnostic_reports" crates/engine-native/src/desktop/runtime.rs
rg -n "native audio output at frame \\{frame\\}: \\{report\\}" crates/engine-native/src/desktop/runtime.rs
rg -n "wrote \\{underrun_delta\\} silent sample\\(s\\) because the output ring was empty" crates/engine-native/src/desktop/runtime.rs
rg -n "underrun_samples" crates/engine-native/src/desktop/audio/output.rs crates/engine-native/src/desktop/audio/mod.rs crates/engine-native/src/desktop/runtime.rs crates/engine-native/src/desktop/smoke.rs
rg -n "audio_output_diagnostic_reports_only_new_failures" crates/engine-native/src/desktop/runtime.rs
rg -n "runtime.take_audio_with_backend\\(audio_config, Box::new\\(audio_backend\\)\\)" crates/engine-native/src/desktop/runtime.rs
rg -n "NativeAudioPump::new\\(audio_config\\)" crates/engine-native/src/desktop/runtime.rs
rg -n "sample_count_for_dt\\(frame_step\\.dt\\)" crates/engine-native/src/desktop/runtime.rs
rg -n "audio_pump_primes_then_tracks_elapsed_time" crates/engine-native/src/desktop/runtime.rs
rg -n "audio_pump_preserves_fractional_frames" crates/engine-native/src/desktop/runtime.rs
rg -n "MAX_NATIVE_AUDIO_SAMPLE_RATE" crates/engine-native/src/desktop/runtime.rs
rg -n "MAX_NATIVE_AUDIO_CHANNELS" crates/engine-native/src/desktop/runtime.rs
rg -n "native_audio_max_frame_buffer_samples\\(config\\)\\?" crates/engine-native/src/desktop/runtime.rs
rg -n "output_ring_capacity_samples\\(mix_format\\)\\?" crates/engine-native/src/desktop/audio/output.rs
rg -n "MAX_OUTPUT_RING_SAMPLES" crates/engine-native/src/desktop/audio/output.rs
rg -n "stream_errors" crates/engine-native/src/desktop/audio/output.rs crates/engine-native/src/desktop/audio/mod.rs crates/engine-native/src/desktop/smoke.rs crates/engine-native/examples/audio_smoke.rs
rg -n "record_stream_error" crates/engine-native/src/desktop/audio/output.rs
rg -n "stream_errors_are_counted_for_audio_smoke_diagnostics" crates/engine-native/src/desktop/audio/output.rs
rg -n "i16_sample_to_unit_f32" crates/engine-native/src/desktop/audio/output.rs
rg -n "sample as f32 / -\\(i16::MIN as f32\\)" crates/engine-native/src/desktop/audio/output.rs
rg -n "callback_sample_conversion_stays_in_unit_range" crates/engine-native/src/desktop/audio/output.rs
rg -n "runtime audio stream error\\(s\\)" crates/engine-native/src/desktop/smoke.rs
rg -n "audio_smoke_failure" crates/engine-native/src/desktop/smoke.rs
rg -n "audio_smoke_device_proven" crates/engine-native/src/desktop/smoke.rs
rg -n "dropped .* sample\\(s\\) before proving real-device output" crates/engine-native/src/desktop/smoke.rs
rg -n "audio_smoke_success_requires_clean_callback_output" crates/engine-native/src/desktop/smoke.rs
rg -n "fn audio_startup_error" crates/engine-native/src/desktop/audio/output.rs
rg -n "fn audio_startup_hint" crates/engine-native/src/desktop/audio/output.rs
rg -n "does not fall back to silent audio" crates/engine-native/src/desktop/audio/output.rs
rg -n "OS audio permissions" crates/engine-native/src/desktop/audio/output.rs
rg -n "Adjust GameConfig audio sample rate" crates/engine-native/src/desktop/audio/output.rs
rg -n "audio_startup_errors_are_actionable_and_strict" crates/engine-native/src/desktop/audio/output.rs
rg -n "audio_backend_startup_unavailable_reason\\(&error\\)" crates/engine-native/src/desktop/smoke.rs
rg -n "native audio smoke backend startup failed" crates/engine-native/src/desktop/smoke.rs
rg -n "fn audio_backend_startup_unavailable_reason" crates/engine-native/src/desktop/smoke.rs
rg -n "native audio failed to find default output device" crates/engine-native/src/desktop/smoke.rs
rg -n "native audio failed to query supported output configs" crates/engine-native/src/desktop/smoke.rs
rg -n "native audio failed to select requested output format" crates/engine-native/src/desktop/smoke.rs
rg -n "native audio failed to build output stream" crates/engine-native/src/desktop/smoke.rs
rg -n "native audio failed to start output stream" crates/engine-native/src/desktop/smoke.rs
rg -n "audio_backend_startup_classification_only_marks_device_output_unavailable" crates/engine-native/src/desktop/smoke.rs
rg -n "native audio decode worker failed to start" crates/engine-native/src/desktop/smoke.rs
rg -n "output ring requires" crates/engine-native/src/desktop/smoke.rs
rg -n "SoftwareAudioBackend" spec/references/game-engine-guide.md
rg -n "cpal" spec/references/game-engine-guide.md
rg -n "do not fall back to silent playback" spec/references/game-engine-guide.md
if rg -n "Native, mobile, and libretro software-mixer backends remain future|current implemented audible backend is wasm|future native / libretro / mobile|native / libretro / mobile.*future work|future software-mixer backends only|future software mixers only|native backends\\)" spec/references/game-engine-guide.md; then
    echo "guide still describes native desktop audio as future work" >&2
    exit 1
fi
rg -n "#\\[cfg\\(feature = \"smoke\"\\)\\]" crates/engine-native/src/desktop/runtime.rs
rg -n "RuntimeAudioMode::SilentForVisualSmoke => Ok\\(NativeRuntimeAudio" crates/engine-native/src/desktop/runtime.rs
rg -n "audio: runtime.take_audio\\(audio_config\\)\\?" crates/engine-native/src/desktop/runtime.rs
rg -n "audio_mode: RuntimeAudioMode::SilentForVisualSmoke" crates/engine-native/src/desktop/smoke.rs
if rg -n "Audio::new\\(" crates/engine-native/src/desktop --glob '"'"'!runtime.rs'"'"'; then
    echo "silent Audio::new found outside runtime smoke branch" >&2
    exit 1
fi
silent_refs=$(rg -n "SilentForVisualSmoke" crates/engine-native/src/desktop | cut -d: -f1 | sort -u)
allowed_refs=$'"'"'crates/engine-native/src/desktop/runtime.rs\ncrates/engine-native/src/desktop/smoke.rs'"'"'
if [[ "$silent_refs" != "$allowed_refs" ]]; then
    echo "unexpected SilentForVisualSmoke references:" >&2
    printf "%s\n" "$silent_refs" >&2
    exit 1
fi
'

run_source_check \
    "source:native-worker-startup-errors" \
    "native desktop worker threads use named builders and propagate startup errors" \
    "$log_dir/source_native_worker_startup_errors.log" \
    '
set -euo pipefail
if rg -n "thread::spawn|std::thread::spawn" crates/engine-native/src/desktop crates/engine-audio/src --glob "!**/tests/**"; then
    echo "bare thread::spawn found in native desktop runtime; use ThreadBuilder and propagate startup errors" >&2
    exit 1
fi
rg -n "pub\\(super\\) fn join_worker_with_warning\\(worker: JoinHandle<\\(\\)>\\)" crates/engine-native/src/desktop/diagnostics.rs
rg -n "native worker .* panicked during shutdown" crates/engine-native/src/desktop/diagnostics.rs
rg -n "worker_join_warning_names_worker_and_panic_payload" crates/engine-native/src/desktop/diagnostics.rs
rg -n "join_worker_with_warning\\(worker\\)" crates/engine-native/src/desktop/loader.rs crates/engine-audio/src/audio/stream/worker.rs
rg -n "join_worker_with_warning\\(handle\\)" crates/engine-audio/src/audio/decoder.rs
if rg -n "let _ = .*\\.join\\(" crates/engine-native/src/desktop crates/engine-audio/src; then
    echo "native worker join failure is ignored" >&2
    exit 1
fi
rg -n "ThreadBuilder::new\\(\\)" crates/engine-native/src/desktop/loader.rs
rg -n "engine-native-load-worker-" crates/engine-native/src/desktop/loader.rs
rg -n "native asset load worker .* failed to start" crates/engine-native/src/desktop/loader.rs
rg -n "ThreadBuilder::new\\(\\)" crates/engine-audio/src/audio/decoder.rs
rg -n "engine-audio-audio-decode-worker" crates/engine-audio/src/audio/decoder.rs
rg -n "software audio decode worker failed to start" crates/engine-audio/src/audio/decoder.rs
rg -n "worker_shutdown_cancels_active_decode_and_joins" crates/engine-audio/src/audio/decoder.rs
if rg -n "let _ = completion_tx\\.send" crates/engine-audio/src/audio/decoder.rs; then
    echo "native audio decode worker ignores disconnected completion receiver" >&2
    exit 1
fi
rg -n "ThreadBuilder::new\\(\\)" crates/engine-audio/src/audio/stream/worker.rs
rg -n "engine-audio-audio-mp3-stream-worker" crates/engine-audio/src/audio/stream/worker.rs
rg -n "software streamed MP3 worker failed to start" crates/engine-audio/src/audio/stream/worker.rs
if rg -n "let _ = sender\\.send\\(StreamMessage::Error" crates/engine-audio/src/audio/stream/worker.rs; then
    echo "native streamed MP3 worker ignores disconnected error receiver" >&2
    exit 1
fi
if rg -n "let _ = mix_format" crates/engine-audio/src/audio/mixer.rs; then
    echo "native resident audio playback constructor ignores mix format" >&2
    exit 1
fi
'

run_source_check \
    "source:native-gl-resource-cleanup" \
    "native desktop GL resources are explicitly deleted while the context is current" \
    "$log_dir/source_native_gl_resource_cleanup.log" \
    '
set -euo pipefail
rg -n "impl Drop for NativeGl" crates/engine-native/src/desktop/gl/mod.rs
rg -n -F "renderer.delete_with_current_context()" crates/engine-native/src/desktop/gl/mod.rs
rg -n "textures\\.delete_all_with_current_context\\(&self\\.gl\\)" crates/engine-glow/src/lib.rs
rg -n "buffers\\.delete_with_current_context\\(&self\\.gl\\)" crates/engine-glow/src/lib.rs
rg -n "program\\.delete_with_current_context\\(&self\\.gl\\)" crates/engine-glow/src/lib.rs
rg -n "fn delete_with_current_context\\(&mut self, gl: &glow::Context\\)" crates/engine-glow/src/buffers.rs
rg -n "gl\\.delete_buffer\\(self\\.vertex\\)" crates/engine-glow/src/buffers.rs
rg -n "gl\\.delete_buffer\\(self\\.index\\)" crates/engine-glow/src/buffers.rs
rg -n "fn delete_with_current_context\\(&mut self, gl: &glow::Context\\)" crates/engine-glow/src/shader.rs
rg -n "gl\\.delete_program\\(self\\.program\\)" crates/engine-glow/src/shader.rs
rg -n "gl\\.delete_program\\(program\\)" crates/engine-glow/src/shader.rs
'

run_source_check \
    "source:native-runtime-diagnostics" \
    "native desktop runtime has startup hints, bounded host report diagnostics, and stopped/error redraw guards" \
    "$log_dir/source_native_runtime_diagnostics.log" \
    '
set -euo pipefail
rg -n "mod diagnostics" crates/engine-native/src/desktop/mod.rs
rg -n "mod event_loop" crates/engine-native/src/desktop/mod.rs
rg -n "use super::diagnostics::\\{should_request_redraw, HostReportLimiter\\}" crates/engine-native/src/desktop/runtime.rs
rg -n "use super::event_loop::create_event_loop" crates/engine-native/src/desktop/runtime.rs
rg -n "display_startup_hint" crates/engine-native/src/desktop/event_loop.rs
rg -n "fn create_event_loop\\(\\) -> anyhow::Result<EventLoop<\\(\\)>>" crates/engine-native/src/desktop/event_loop.rs
rg -n "configure_platform_backend\\(&mut builder\\)" crates/engine-native/src/desktop/event_loop.rs
rg -n "EventLoopBuilderExtX11" crates/engine-native/src/desktop/event_loop.rs
rg -n "fn should_prefer_x11_backend" crates/engine-native/src/desktop/event_loop.rs
rg -n "linux_dual_display_sessions_prefer_x11" crates/engine-native/src/desktop/event_loop.rs
rg -n "linux_single_backend_sessions_keep_winit_default" crates/engine-native/src/desktop/event_loop.rs
rg -n "display_startup_hint" crates/engine-native/src/desktop/diagnostics.rs
rg -n "use super::super::diagnostics::display_startup_hint" crates/engine-native/src/desktop/gl/context.rs
rg -n "native_display_startup_error" crates/engine-native/src/desktop/gl/context.rs
rg -n "native_display_startup_error_includes_graphical_session_hint" crates/engine-native/src/desktop/gl/context.rs
rg -n "OpenGL context creation" crates/engine-native/src/desktop/gl/context.rs
rg -n "fn swap_interval_warning\\(detail: impl std::fmt::Display\\) -> String" crates/engine-native/src/desktop/gl/context.rs
rg -n "native OpenGL swap interval setup failed" crates/engine-native/src/desktop/gl/context.rs
rg -n "swap_interval_warning_names_frame_pacing_risk" crates/engine-native/src/desktop/gl/context.rs
if rg -n "let _ = surface\\.set_swap_interval" crates/engine-native/src/desktop/gl/context.rs; then
    echo "native swap interval setup failure is ignored" >&2
    exit 1
fi
rg -n "MAX_NATIVE_HOST_REPORTS_PER_FRAME" crates/engine-native/src/desktop/diagnostics.rs
rg -n "bounded_host_reports" crates/engine-native/src/desktop/diagnostics.rs
rg -n "HostReportLimiter" crates/engine-native/src/desktop/diagnostics.rs crates/engine-native/src/desktop/runtime.rs
rg -n "host_report_limiter_counts_suppressed_reports_inline" crates/engine-native/src/desktop/diagnostics.rs
rg -n "enum NativeHostEffectAction" crates/engine-native/src/desktop/runtime.rs
rg -n "collect_host_effect_actions\\(effects: \\&\\[HostEffect\\]\\) -> Vec<NativeHostEffectAction>" crates/engine-native/src/desktop/runtime.rs
rg -n "NativeHostEffectAction::RequestOutputSize" crates/engine-native/src/desktop/runtime.rs
rg -n "pub\\(crate\\) fn request_inner_size\\(&self, size: UVec2\\) -> Option<UVec2>" crates/engine-native/src/desktop/gl/context.rs
rg -n "fn output_size_request_report\\(requested: UVec2, applied: UVec2\\) -> Option<String>" crates/engine-native/src/desktop/runtime.rs
rg -n "native output size request was adjusted by the platform" crates/engine-native/src/desktop/runtime.rs
rg -n "output_size_request_report_names_platform_adjustments" crates/engine-native/src/desktop/runtime.rs
rg -n "host_effect_actions_preserve_order_and_cover_all_native_effects" crates/engine-native/src/desktop/runtime.rs
rg -n "suppressed \\{\\} additional report\\(s\\) this frame" crates/engine-native/src/desktop/runtime.rs
rg -n "host_report_bound_keeps_first_reports_and_counts_suppressed" crates/engine-native/src/desktop/diagnostics.rs
rg -n "if should_request_redraw\\(self\\.error\\.is_some\\(\\), state\\.stopped\\)" crates/engine-native/src/desktop/runtime.rs
rg -n "fn should_request_redraw\\(has_error: bool, stopped: bool\\) -> bool" crates/engine-native/src/desktop/diagnostics.rs
rg -n "redraw_requests_stop_after_runtime_stops" crates/engine-native/src/desktop/diagnostics.rs
rg -n "redraw_requests_stop_after_runtime_errors" crates/engine-native/src/desktop/diagnostics.rs
rg -n "should_resize_surface_for_window_event" crates/engine-native/src/desktop/runtime.rs
rg -n "WindowEvent::Resized\\(_\\) \\| WindowEvent::ScaleFactorChanged" crates/engine-native/src/desktop/runtime.rs
rg -n "surface_resize_predicate_tracks_window_resize_events" crates/engine-native/src/desktop/runtime.rs
rg -n "native runtime rejected game internal resolution" crates/engine-native/src/desktop/runtime.rs
rg -n "event_loop_exited_before_runtime_started" crates/engine-native/src/desktop/runtime.rs
rg -n "native event loop exited before desktop runtime started" crates/engine-native/src/desktop/runtime.rs
rg -n "event_loop_exit_before_runtime_start_is_an_error" crates/engine-native/src/desktop/runtime.rs
rg -n "native desktop window/OpenGL startup failed" crates/engine-native/src/desktop/runtime.rs
rg -n "native audio startup failed" crates/engine-native/src/desktop/runtime.rs
rg -n "native input startup failed" crates/engine-native/src/desktop/runtime.rs
rg -n "native game construction failed" crates/engine-native/src/desktop/runtime.rs
rg -n "native frame \\{\\} asset completion prepare failed" crates/engine-native/src/desktop/runtime.rs
rg -n "native frame \\{\\} renderer asset prepare failed" crates/engine-native/src/desktop/runtime.rs
rg -n "native frame \\{\\} audio asset prepare failed" crates/engine-native/src/desktop/runtime.rs
rg -n "native frame \\{\\} game frame failed" crates/engine-native/src/desktop/runtime.rs
rg -n "native frame \\{\\} audio pump failed" crates/engine-native/src/desktop/runtime.rs
rg -n "native frame \\{\\} OpenGL render failed" crates/engine-native/src/desktop/runtime.rs
rg -n "native frame \\{\\} buffer swap failed" crates/engine-native/src/desktop/runtime.rs
rg -n "native graphics reset rejected refreshed renderer capabilities" crates/engine-native/src/desktop/runtime.rs
rg -n "native game graphics-reset callback failed" crates/engine-native/src/desktop/runtime.rs
'

run_source_check \
    "source:native-visual-capture-validation" \
    "native visual smoke capture validates checked RGBA/RGB byte lengths before pixel assertions and PPM writes" \
    "$log_dir/source_native_visual_capture_validation.log" \
    '
set -euo pipefail
rg -n "pub fn validate_rgba8_len\\(&self\\) -> anyhow::Result<usize>" crates/engine-native/src/desktop/smoke.rs
rg -n "fn capture_rgba8_len\\(size: UVec2\\) -> anyhow::Result<usize>" crates/engine-native/src/desktop/smoke.rs
rg -n "fn capture_rgb8_len\\(size: UVec2\\) -> anyhow::Result<usize>" crates/engine-native/src/desktop/smoke.rs
rg -n "checked_capture_byte_len" crates/engine-native/src/desktop/smoke.rs
rg -n "pub\\(crate\\) fn capture_rgba8\\(&self, size: UVec2\\) -> anyhow::Result<Vec<u8>>" crates/engine-native/src/desktop/gl/mod.rs
rg -n "fn checked_capture_rgba8_len\\(size: UVec2\\) -> anyhow::Result<usize>" crates/engine-glow/src/capture.rs
rg -n "OpenGL capture read_pixels" crates/engine-glow/src/capture.rs
rg -n "flip_rgba8_rows_to_top_left_origin\\(&mut pixels, size\\)\\?" crates/engine-glow/src/capture.rs
rg -n "fn flip_rgba8_rows_to_top_left_origin\\(pixels: &mut \\[u8\\], size: UVec2\\) -> anyhow::Result<\\(\\)>" crates/engine-glow/src/capture.rs
rg -n "native frame \\{\\} OpenGL capture failed" crates/engine-native/src/desktop/runtime.rs
rg -n "capture_byte_lengths_are_checked" crates/engine-native/src/desktop/smoke.rs
rg -n "capture_rgba8_byte_length_is_checked" crates/engine-glow/src/capture.rs
rg -n "capture_rgba8_rows_are_flipped_to_top_left_origin" crates/engine-glow/src/capture.rs
rg -n "capture_validates_exact_rgba8_length" crates/engine-native/src/desktop/smoke.rs
rg -n "capture\\.validate_rgba8_len\\(\\)" crates/engine-native/src/desktop/smoke.rs
rg -n "capture\\.validate_rgba8_len\\(\\)\\?" crates/engine-native/examples/clear_color_smoke.rs
'

run_source_check \
    "source:native-output-scale-routing" \
    "native desktop routes current drawable size through ProjectionFit into renderer output context for text scale and snapping" \
    "$log_dir/source_native_output_scale_routing.log" \
    '
set -euo pipefail
rg -n "let physical_output_size = self\\.windowed\\.physical_size\\(\\)" crates/engine-native/src/desktop/runtime.rs
rg -n "render\\(&mut self\\.renderer, physical_output_size\\)" crates/engine-native/src/desktop/runtime.rs
rg -n "let fit = viewport\\.fit_to_physical_output\\(physical_output_size\\)" crates/engine-glow/src/lib.rs
rg -n "RendererOutputContext::from_projection_fit\\(fit\\)" crates/engine-glow/src/lib.rs
rg -n "output_context\\.ttf_raster_scale" crates/engine-core/src/renderer/extract/primitives.rs
rg -n "output_context\\.snap_quad_origin" crates/engine-core/src/text/render.rs
rg -n "Native desktop derives the same .* current window drawable size" spec/references/game-engine-guide.md
rg -n "wasm and native desktop do this now" spec/references/game-engine-guide.md
if rg -n "native/mobile/libretro visible output-scale policy remains future work|native visible output-scale policy remains future work" spec/references/game-engine-guide.md; then
    echo "guide still describes native output-scale routing as future work" >&2
    exit 1
fi
'

run_source_check \
    "source:backlog-desktop-scope-alignment" \
    "backlog treats native desktop runtime/audio/controller/output-scale as consumed by current desktop plans while keeping mobile and unverified frontend/device coverage explicit" \
    "$log_dir/source_backlog_desktop_scope_alignment.log" \
    '
set -euo pipefail
rg -n "### Mobile and Libretro Runtime Host Implementations" spec/backlog.md
rg -n "native desktop rendering, loading, lifecycle, audio, controller input, diagnostics, and production-verifier coverage are now owned by plans .*0028.*, .*0029.*, and .*0030" spec/backlog.md
rg -n "Plans .*0028.*, .*0029.*, and .*0030.*consume native desktop visible runtime, audible output, and controller coverage" spec/backlog.md
rg -n "hardware-backed desktop evidence" spec/backlog.md
rg -n "native desktop output-scale routing consumed by 0026\\.02, 0026\\.03, and 0028" spec/backlog.md
rg -n "plan .*0028.* routes native desktop drawable size through .*ProjectionFit.* renderer output context" spec/backlog.md
rg -n "native desktop audible output for PCM, resident WAV/OGG, and memory-bounded streamed MP3 byte sources" spec/backlog.md
if rg -n "Native, Mobile, and Libretro Runtime Host Implementations|native controller coverage.*remain open|Native/mobile/libretro visible output-scale behavior still needs|resident MP3" spec/backlog.md; then
    echo "backlog still contains stale native desktop scope language" >&2
    exit 1
fi
'

run_source_check \
    "source:native-controller-production-path" \
    "native desktop controller input uses gilrs, shared host mapping, stable slots, focus invalidation, and bounded event diagnostics" \
    "$log_dir/source_native_controller_production_path.log" \
    '
set -euo pipefail
rg -n "gilrs = \"0\\.11\\.2\"" crates/engine-native/Cargo.toml
rg -n "Gilrs::new\\(\\)" crates/engine-native/src/desktop/input/controller.rs
rg -n "controller_backend_error_message" crates/engine-native/src/desktop/input/controller.rs
rg -n "MAX_CONTROLLER_EVENTS_PER_FRAME" crates/engine-native/src/desktop/input/controller.rs
rg -n "should_log_controller_event_cap" crates/engine-native/src/desktop/input/controller.rs
rg -n "controller_event_cap_diagnostic_logs_once_when_cap_is_reached" crates/engine-native/src/desktop/input/controller.rs
rg -n "HostControllerInput::new\\(config\\)" crates/engine-native/src/desktop/input/controller.rs
rg -n "NativeGamepadId\\(usize::from\\(id\\)\\)" crates/engine-native/src/desktop/input/controller.rs
rg -n "slot_policy_reuses_existing_ids_without_compaction" crates/engine-native/src/desktop/input/controller.rs
rg -n "focus_invalidation_suppresses_until_raw_release" crates/engine-native/src/desktop/input/controller.rs
rg -n "self\\.controller\\.invalidate_current\\(\\)" crates/engine-native/src/desktop/input/mod.rs
rg -n "Button::South, HostControllerButton::South" crates/engine-native/src/desktop/input/controller.rs
rg -n "Axis::LeftStickX" crates/engine-native/src/desktop/input/controller.rs
'

run_source_check \
    "source:mobile-seam-inspection" \
    "mobile host seam remains target-gated and does not pull desktop-native runtime code" \
    "$log_dir/source_mobile_seam_inspection.log" \
    '
set -euo pipefail
rg -n "target_os = \"android\"|target_os = \"ios\"" crates/engine/Cargo.toml crates/engine/src/lib.rs
rg -n "engine-mobile = \\{ path = \"../engine-mobile\" \\}" crates/engine/Cargo.toml
rg -n "pub fn run<G: Game>\\(\\) -> anyhow::Result<\\(\\)>" crates/engine-mobile/src/lib.rs
rg -n "macro_rules! export_app" crates/engine-mobile/src/lib.rs
if rg -n "engine_native|cpal|gilrs|winit|glutin" crates/engine-mobile; then
    echo "mobile seam references desktop-native implementation or dependencies" >&2
    exit 1
fi
'

run_source_check \
    "source:example-platform-neutrality" \
    "native-supported examples use thin launchers and keep shared game logic platform-neutral" \
    "$log_dir/source_example_platform_neutrality.log" \
    '
set -euo pipefail
found=0
for manifest in examples/*/Cargo.toml; do
    package=$(awk -F "\"" "/^name = / { print \$2; exit }" "$manifest")
    native=$(awk "
        /^\\[package\\.metadata\\.example\\]/ { in_metadata = 1; next }
        /^\\[/ { in_metadata = 0 }
        in_metadata && /^native = true/ { print \"true\"; exit }
    " "$manifest")
    [[ "$native" == "true" ]] || continue
    found=1
    crate_dir=$(dirname "$manifest")
    launcher="$crate_dir/src/main.rs"
    shared="$crate_dir/src/lib.rs"
    if [[ ! -f "$launcher" ]]; then
        echo "$crate_dir is native-supported but has no src/main.rs launcher" >&2
        exit 1
    fi
    if [[ ! -f "$shared" ]]; then
        echo "$crate_dir has no shared src/lib.rs game logic" >&2
        exit 1
    fi
    if ! rg -n -F "engine::run!(" "$launcher"; then
        echo "$launcher does not call engine::run!" >&2
        exit 1
    fi
    if rg -n "^(use|mod|pub mod|fn |pub fn |struct |enum |impl )" "$launcher"; then
        echo "$launcher contains launcher logic beyond engine::run!" >&2
        exit 1
    fi
    if rg -n "cfg\\((target_|feature\\s*=|all\\(|any\\(|not\\()|engine_native|engine_wasm|engine_libretro|engine_mobile|winit|glutin|cpal|gilrs" "$shared"; then
        echo "$shared contains host-specific imports or cfgs" >&2
        exit 1
    fi
    if ! rg -n "use engine::prelude::\\*;" "$shared"; then
        echo "$shared does not import the platform-neutral engine prelude" >&2
        exit 1
    fi
    echo "checked native example wrapper and shared logic: $package"
done
if (( found == 0 )); then
    echo "no native-supported examples found" >&2
    exit 1
fi
'

mobile_target=""
if command -v rustup >/dev/null 2>&1; then
    installed_targets="$(rustup target list --installed 2>/dev/null || true)"
    for candidate in aarch64-linux-android armv7-linux-androideabi x86_64-linux-android aarch64-apple-ios x86_64-apple-ios; do
        if grep -qx "$candidate" <<<"$installed_targets"; then
            mobile_target="$candidate"
            break
        fi
    done
fi

if [[ -n "$mobile_target" ]]; then
    run_required_step \
        "mobile:clear-color-check" \
        "representative mobile target compile check passes for $mobile_target" \
        "$log_dir/mobile_clear_color_check.log" \
        "$cargo_bin" check -p clear-color --target "$mobile_target"
else
    record_result \
        "mobile:clear-color-check" \
        "not_available" \
        "no Android or iOS Rust target is installed for mobile seam verification" \
        ""
    mark_unavailable
fi

if (( failed == 0 && unavailable == 0 )); then
    echo "Production desktop verification passed."
    echo "Verification report: $report_path"
    exit 0
fi

if (( failed == 0 && unavailable != 0 && allow_unavailable == 1 )); then
    echo "Production desktop verification completed with unavailable hardware or target surfaces."
    echo "This is diagnostic coverage, not production proof."
    echo "Verification report: $report_path"
    exit 0
fi

if (( failed != 0 )); then
    echo "Production desktop verification failed. Logs are in $log_dir." >&2
fi
if (( unavailable != 0 )); then
    echo "Production desktop verification could not prove every required surface because hardware or a target toolchain was unavailable." >&2
fi
echo "Verification report: $report_path" >&2
exit 1
