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
            guide: "guide §1, §6 Core Game trait",
            feature: "Game lifecycle and engine::run!",
            page: "/concepts/game-lifecycle/",
            example: "clear-color",
            snippet: "minimal-game::game",
            status: "compiled snippet + source example checked",
        },
        CoverageRow {
            guide: "guide §1 FrameContext, §6 FrameContext",
            feature: "FrameContext and per-frame services",
            page: "/concepts/frame-context/",
            example: "platform-scene",
            snippet: "minimal-game::frame",
            status: "compiled snippet + source example checked",
        },
        CoverageRow {
            guide: "guide §3.1, §6 Assets",
            feature: "Assets, loading, loaders, images",
            page: "/concepts/assets-loading/",
            example: "bouncing-sprite",
            snippet: "quick-start existing example",
            status: "prose/API + source example checked",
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
            feature: "Atlases and atlas regions",
            page: "/concepts/atlases-sprites/",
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
            feature: "Text, TTF, bitmap fonts",
            page: "/concepts/text-fonts/",
            example: "text-hud, bitmap-font-mugen",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §3.11, §6 Audio",
            feature: "Audio playback, groups, pause/resume",
            page: "/concepts/audio/",
            example: "platform-scene",
            snippet: "example source",
            status: "prose/API + source example checked",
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
            snippet: "illustrative",
            status: "prose/API checked",
        },
        CoverageRow {
            guide: "guide §1, Appendix B",
            feature: "Host targets and packaging boundaries",
            page: "/concepts/host-targets/",
            example: "all examples",
            snippet: "minimal-game::game",
            status: "compiled snippet + runtime matrix checked",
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
            guide: "guide §6 Loaders, Appendix A",
            feature: "Custom asset pipelines",
            page: "/advanced/custom-asset-pipelines/",
            example: "custom-loader-atlas",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide Appendix A",
            feature: "M.U.G.E.N-inspired workflows",
            page: "/advanced/mugen-workflows/",
            example: "bitmap-font-mugen",
            snippet: "example source",
            status: "prose/API + source example checked",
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
            example: "text-hud, bitmap-font-mugen",
            snippet: "example source",
            status: "prose/API + source example checked",
        },
        CoverageRow {
            guide: "guide §1, Appendix B",
            feature: "Portability guidance",
            page: "/advanced/portability/",
            example: "all examples",
            snippet: "minimal-game::game",
            status: "compiled snippet + runtime matrix checked",
        },
        CoverageRow {
            guide: "guide Appendix B",
            feature: "Future host-runner packaging boundaries",
            page: "/advanced/future-host-packaging/",
            example: "host target docs",
            snippet: "illustrative",
            status: "prose/API + runtime matrix checked",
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
    let trimmed = page.trim_matches('/');
    PathBuf::from("docs/content")
        .join(trimmed)
        .with_extension("md")
}
