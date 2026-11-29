#!/usr/bin/env bash
# Exercise smoke orchestration with fake Cargo artifacts, without compiling Rust
# or requiring a display/audio device. The timeout shim records its exact argv.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
fixture_root="$(mktemp -d "${TMPDIR:-/tmp}/native smoke timeout.XXXXXX")"
trap 'rm -rf "$fixture_root"' EXIT
mkdir -p "$fixture_root/bin" "$fixture_root/artifact paths"
export FIXTURE_ROOT="$fixture_root" REPO_ROOT="$repo_root"
export REAL_TIMEOUT="$(command -v timeout)"
[[ -n "$REAL_TIMEOUT" ]] || { echo 'This regression requires timeout.' >&2; exit 1; }

cat >"$fixture_root/bin/cargo" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >>"$CASE_DIR/cargo.calls"
command="$1"
shift
if [[ "$command" == check ]]; then exit 0; fi
package=rge-native
previous=""
for argument in "$@"; do
    if [[ "$previous" == -p ]]; then package="$argument"; fi
    previous="$argument"
done
# Packages are published as rge-*; their folders and libraries keep the
# engine-* and engine_* names.
crate_dir="engine-${package#rge-}"
target="${crate_dir//-/_}"
kind=lib
if [[ "$command" == build ]]; then
    kind=example
    while (( $# )); do
        if [[ "$1" == --example ]]; then target="$2"; break; fi
        shift
    done
elif [[ "$command" != test ]]; then
    echo 'Unexpected Cargo execution command' >&2
    exit 99
fi
if [[ "$FAKE_CASE" == slow && "$kind" == lib ]]; then sleep 0.5; fi
if [[ "$FAKE_CASE" == build_failure && "$kind" == lib ]] || \
    [[ "$FAKE_CASE" == example_failure && "$target" == clear_color_smoke ]]; then
    # Exit 124 from the build must remain a build failure, not a runtime timeout.
    echo 'synthetic compiler failure' >&2
    exit 124
fi
json_string() {
    local value="$1"
    value="${value//\\/\\\\}"
    value="${value//\"/\\\"}"
    printf '"%s"' "$value"
}
emit() {
    local manifest="$1" target_name="$2" executable="$3" reason="${4:-compiler-artifact}"
    printf '{"reason":"%s","package_id":"path+file://%s/crates/%s#0.1.0","manifest_path":' "$reason" "$REPO_ROOT" "$crate_dir"
    json_string "$manifest"
    printf ',"target":{"kind":["%s"],"name":"%s"},"profile":{"test":true},"executable":' "$kind" "$target_name"
    if [[ "$executable" == null ]]; then printf null; else json_string "$executable"; fi
    printf '}\n'
}
artifact="$FIXTURE_ROOT/artifact paths/$target"
# Decoys prove that target name alone, diagnostic JSON, and null executables
# cannot select a dependency, another target, or a non-executable artifact.
emit "$REPO_ROOT/dependency/Cargo.toml" "$target" /wrong/dependency
emit "$REPO_ROOT/crates/$crate_dir/Cargo.toml" other_target /wrong/target
emit "$REPO_ROOT/crates/$crate_dir/Cargo.toml" "$target" null
emit "$REPO_ROOT/crates/$crate_dir/Cargo.toml" "$target" /wrong/diagnostic compiler-message
if [[ "$FAKE_CASE" != missing ]]; then
    emit "$REPO_ROOT/crates/$crate_dir/Cargo.toml" "$target" "$artifact"
fi
if [[ "$FAKE_CASE" == duplicate ]]; then
    emit "$REPO_ROOT/crates/$crate_dir/Cargo.toml" "$target" "$artifact"
fi
SH

cat >"$fixture_root/bin/timeout" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$@" >>"$CASE_DIR/timeout.args"
for argument in "$@"; do
    if [[ "$argument" == "$CARGO" ]]; then
        echo 'Cargo must never run through timeout' >&2
        exit 99
    fi
done
exec "$REAL_TIMEOUT" "$@"
SH

cat >"$fixture_root/artifact paths/driver" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$0" >>"$CASE_DIR/artifacts.calls"
if [[ "$0" == */engine_native || "$0" == */engine_audio ]]; then
    if [[ "$FAKE_CASE" == zero_tests ]]; then
        echo "test result: ok. 0 passed; 0 failed"
    else
        echo "test result: ok. 1 passed; 0 failed"
    fi
fi
if [[ "$FAKE_CASE" == hang && "$0" == */audio_smoke ]]; then exec sleep 5; fi
for variable in NATIVE_SMOKE_CAPTURE NATIVE_TEXTURED_SMOKE_CAPTURE \
    NATIVE_VISUAL_FEATURE_SMOKE_CAPTURE NATIVE_SHARED_CLEAR_COLOR_SMOKE_CAPTURE \
    NATIVE_SHARED_MESH_BASICS_SMOKE_CAPTURE NATIVE_SHARED_PLATFORM_SCENE_SMOKE_CAPTURE \
    NATIVE_RETAINED_FRAME_SMOKE_CAPTURE; do
    if [[ -n "${!variable:-}" ]]; then printf 'P3\n1 1\n255\n0 0 0\n' >"${!variable}"; fi
done
SH
chmod +x "$fixture_root/bin/cargo" "$fixture_root/bin/timeout" "$fixture_root/artifact paths/driver"
for target in engine_native engine_audio clear_color_smoke textured_smoke visual_feature_smoke \
    shared_clear_color_smoke shared_mesh_basics_smoke shared_platform_scene_smoke audio_smoke \
    retained_frame_smoke; do
    cp "$fixture_root/artifact paths/driver" "$fixture_root/artifact paths/$target"
done

run_case() {
    export FAKE_CASE="$1" CASE_DIR="$fixture_root/$1"
    mkdir -p "$CASE_DIR"
    export CARGO="$fixture_root/bin/cargo"
    local status=0
    PATH="$fixture_root/bin:$PATH" \
        NATIVE_DESKTOP_SMOKE_TIMEOUT=0.2s \
        NATIVE_DESKTOP_SMOKE_USE_XVFB=0 \
        NATIVE_DESKTOP_SMOKE_CAPTURE_DIR="$CASE_DIR/capture paths" \
        NATIVE_DESKTOP_SMOKE_LOG_DIR="$CASE_DIR/log paths" \
        NATIVE_DESKTOP_SMOKE_REPORT="$CASE_DIR/report.tsv" \
        bash "$repo_root/scripts/smoke_native_desktop.sh" >"$CASE_DIR/output.log" 2>&1 || status=$?
    if [[ "$FAKE_CASE" == slow ]]; then
        [[ "$status" == 0 ]] || { cat "$CASE_DIR/output.log"; return 1; }
        ! grep -q 'failed\|timed out' "$CASE_DIR/report.tsv"
        [[ "$(grep -c '^test ' "$CASE_DIR/cargo.calls")" == 2 ]]
        grep -q '^test -p rge-native --features smoke --lib --no-run --message-format=json$' "$CASE_DIR/cargo.calls"
        # Seven single smokes and the retained-frame captures (two
        # resolutions, fourteen cases), each built and run once.
        [[ "$(grep -c '^build ' "$CASE_DIR/cargo.calls")" == 35 ]]
        [[ "$(wc -l <"$CASE_DIR/artifacts.calls")" == 41 ]]
        [[ "$(grep -Fxc "$fixture_root/artifact paths/engine_native" "$CASE_DIR/timeout.args")" == 4 ]]
        grep -q '^test -p rge-audio --lib --no-run --message-format=json$' "$CASE_DIR/cargo.calls"
        [[ "$(grep -Fxc "$fixture_root/artifact paths/engine_audio" "$CASE_DIR/timeout.args")" == 2 ]]
        ! grep -q '/wrong/'  "$CASE_DIR/timeout.args"
        ! grep -Fq "$CARGO" "$CASE_DIR/timeout.args"
    else
        [[ "$status" == 1 ]] || { cat "$CASE_DIR/output.log"; return 1; }
        case "$FAKE_CASE" in
            zero_tests)
                [[ "$(grep -c $'\tfailed\t' "$CASE_DIR/report.tsv")" == 6 ]]
                ! grep -q 'timed out' "$CASE_DIR/report.tsv"
                ;;
            hang)
                grep -q $'audio:callback\tfailed\truntime timed out after 0.2s' "$CASE_DIR/report.tsv"
                ;;
            build_failure)
                [[ "$(grep -c 'smoke test build or artifact selection failed' "$CASE_DIR/report.tsv")" == 6 ]]
                ! grep -q 'timed out' "$CASE_DIR/report.tsv"
                ! grep -Fq "$fixture_root/artifact paths/engine_native" "$CASE_DIR/timeout.args"
                ;;
            example_failure)
                grep -q $'visual:clear-color\tfailed\tnative smoke example build or artifact selection failed' "$CASE_DIR/report.tsv"
                ! grep -q 'timed out' "$CASE_DIR/report.tsv"
                ! grep -Fxq "$fixture_root/artifact paths/clear_color_smoke" "$CASE_DIR/timeout.args"
                ;;
            missing|duplicate)
                # Every build: six test filters, the seven single smokes and
                # the 28 retained-frame captures.
                [[ "$(grep -c 'build or artifact selection failed' "$CASE_DIR/report.tsv")" == 41 ]]
                [[ ! -e "$CASE_DIR/timeout.args" ]]
                ;;
        esac
    fi
    echo "native smoke timeout regression: $FAKE_CASE passed"
}

for scenario in slow zero_tests hang build_failure example_failure missing duplicate; do
    run_case "$scenario"
done
