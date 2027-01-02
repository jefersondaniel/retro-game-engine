//! Coverage matrix data for guide sections and public documentation pages.

use std::path::PathBuf;

#[derive(Debug, Clone, Copy)]
pub struct CoverageRow {
    pub guide: &'static str,
    pub feature: &'static str,
    pub page: &'static str,
    pub example: &'static str,
    pub snippet: &'static str,
    pub status: &'static str,
}

pub fn rows() -> &'static [CoverageRow] {
    &[
        CoverageRow {
            guide: "guide §1-§2",
            feature: "Engine ownership model and data flow",
            page: "/concepts/engine-model/",
            example: "clear-color",
            snippet: "course-00::game",
            status: "compiled snippet + prose/API checked",
        },
        CoverageRow {
            guide: "guide §1, §6 Core Game trait",
            feature: "Game lifecycle and engine::run!",
            page: "/concepts/game-lifecycle/",
            example: "clear-color",
            snippet: "course-00::game",
            status: "compiled snippet + source example checked",
        },
        CoverageRow {
            guide: "guide §1 FrameContext, §6 FrameContext",
            feature: "FrameContext and per-frame services",
            page: "/concepts/frame-context/",
            example: "platform-scene",
            snippet: "course-00::frame-still",
            status: "compiled snippet + source example checked",
        },
        CoverageRow {
            guide: "guide §3.1, §6 Assets",
            feature: "Assets, loading, loaders, images",
            page: "/concepts/assets-loading/",
            example: "bouncing-sprite",
            snippet: "course-00::new-still",
            status: "compiled snippet + source example checked",
        },
        CoverageRow {
            guide: "guide §3.1, §6 Asset handles",
            feature: "Indexed images, palettes, palette variants",
            page: "/concepts/images-palettes/",
            example: "palette-sprite",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §3.3",
            feature: "Sprite sheets and sprite regions",
            page: "/concepts/sprite-sheets-atlases/",
            example: "sprite-animation",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §3.4",
            feature: "Sprites and SpriteSource",
            page: "/concepts/atlases-sprites/",
            example: "bouncing-sprite",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §3.2",
            feature: "Typed mutations and render stats",
            page: "/concepts/typed-mutations-diagnostics/",
            example: "blend-clip",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §3.8",
            feature: "Layers, z-order, transforms",
            page: "/concepts/layers-transforms/",
            example: "platform-scene",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §3.5",
            feature: "Viewport, projection, pointer mapping",
            page: "/concepts/viewport-projection/",
            example: "logical-viewport",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §3.6-§3.7",
            feature: "Blend modes and clipping",
            page: "/concepts/blending-clipping/",
            example: "blend-clip",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §3.9",
            feature: "Meshes and texture sources",
            page: "/concepts/meshes/",
            example: "mesh-basics",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §3.10",
            feature: "Text and font loading",
            page: "/concepts/text-fonts/",
            example: "text-hud",
            snippet: "course/00/examples/score_menu.rs::score-menu",
            status: "compiled snippet + source example checked",
        },
        CoverageRow {
            guide: "guide §3.10",
            feature: "Text layout and measurement",
            page: "/concepts/text-layout/",
            example: "concept docs",
            snippet: "reference-core/src/text.rs::wrap-hint",
            status: "compiled snippet + prose/API checked",
        },
        CoverageRow {
            guide: "guide §3.11, §6 Audio",
            feature: "Sound effects, music, pause and browser unlock",
            page: "/concepts/audio/",
            example: "platform-scene, pcm-stream",
            snippet: "course/00/examples/volume.rs::music-keys",
            status: "compiled snippet + prose/API checked",
        },
        CoverageRow {
            guide: "guide §3.11, §6 Audio",
            feature: "Volume groups and saved settings",
            page: "/concepts/audio-settings/",
            example: "concept docs",
            snippet: "course/00/examples/volume.rs::volume-menu",
            status: "compiled snippet + prose/API checked",
        },
        CoverageRow {
            guide: "guide §6 Inputs",
            feature: "Input, keyboard bindings, controllers, pointer",
            page: "/concepts/input/",
            example: "bouncing-sprite, logical-viewport",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §3.12, §6 Errors",
            feature: "Resource release and stale handles",
            page: "/concepts/resource-lifetime/",
            example: "concept docs",
            snippet: "course/00/examples/loading.rs::loading-leave",
            status: "compiled snippet + prose/API checked",
        },
        CoverageRow {
            guide: "guide §1, Appendix B",
            feature: "Host targets and packaging boundaries",
            page: "/concepts/host-targets/",
            example: "all examples",
            snippet: "course-00::game",
            status: "compiled snippet + prose/API checked",
        },
        CoverageRow {
            guide: "guide §2, §6 Renderer",
            feature: "Batching and performance model",
            page: "/advanced/batching-performance/",
            example: "mesh-basics",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §6 Loaders",
            feature: "Custom asset pipelines",
            page: "/advanced/custom-asset-pipelines/",
            example: "custom-loader-sprite-sheet",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §1, §3, §6",
            feature: "Content-driven game architecture",
            page: "/advanced/content-driven-games/",
            example: "custom-loader-sprite-sheet, palette-sprite, platform-scene",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §1, §6 Core Game trait",
            feature: "Round rules, screens and presentation",
            page: "/advanced/organizing-a-game/",
            example: "concept docs",
            snippet: "reference-core/src/simulation.rs::round-rules",
            status: "compiled snippet + prose/API checked",
        },
        CoverageRow {
            guide: "guide §1 Frame pacing",
            feature: "Game-owned fixed steps and input buffering",
            page: "/advanced/time-and-simulation/",
            example: "concept docs",
            snippet: "reference-core/src/simulation.rs::step-clock",
            status: "compiled snippet + prose/API checked",
        },
        CoverageRow {
            guide: "guide §1 Resource lifetime, §3.12",
            feature: "State snapshots and live-resource reconstruction",
            page: "/advanced/state-snapshots/",
            example: "concept docs",
            snippet: "reference-core/src/simulation.rs::rewind-test",
            status: "compiled snippet + prose/API checked",
        },
        CoverageRow {
            guide: "guide Background Workers",
            feature: "Bounded jobs, stale results and worker failures",
            page: "/advanced/jobs-and-workers/",
            example: "concept docs",
            snippet: "reference-core/src/workers.rs::preview-test",
            status: "compiled snippet + prose/API checked",
        },
        CoverageRow {
            guide: "guide §3.11",
            feature: "Advanced audio guidance",
            page: "/advanced/advanced-audio/",
            example: "platform-scene",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §3.10",
            feature: "Advanced text guidance",
            page: "/advanced/advanced-text/",
            example: "text-hud",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §1, Appendix B",
            feature: "Portability guidance",
            page: "/advanced/portability/",
            example: "all examples",
            snippet: "course-00::game",
            status: "compiled snippet + prose/API checked",
        },
        CoverageRow {
            guide: "guide Appendix B",
            feature: "Custom host lifecycle and graphics reset",
            page: "/advanced/writing-a-host/",
            example: "host target docs",
            snippet: "reference-core/tests/host.rs::host-loop",
            status: "compiled snippet + prose/API checked",
        },
        CoverageRow {
            guide: "guide §1",
            feature: "Game folders and launchers",
            page: "/advanced/host-integration/",
            example: "host target docs",
            snippet: "course/00/src/main.rs::launcher",
            status: "compiled snippet + prose/API checked",
        },
    ]
}

pub fn required_pages() -> Vec<PathBuf> {
    let mut pages = vec![
        "docs/content/quick-start/_index.md",
        "docs/content/concepts/_index.md",
        "docs/content/examples/_index.md",
        "docs/content/advanced/_index.md",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect::<Vec<_>>();

    for row in rows() {
        pages.push(page_to_content_path(row.page));
    }
    pages.sort();
    pages.dedup();
    pages
}

fn page_to_content_path(page: &str) -> PathBuf {
    PathBuf::from("docs/content").join(page_file(page))
}

/// A row's page as a link from `docs/coverage-matrix.md` to its source
/// (`content/concepts/audio.md`); `required_pages` checks that it exists.
pub fn page_source_link(page: &str) -> String {
    format!("content/{}", page_file(page))
}

/// `/concepts/audio/` as its file under `docs/content`: `concepts/audio.md`.
fn page_file(page: &str) -> String {
    format!("{}.md", page.trim_matches('/'))
}
