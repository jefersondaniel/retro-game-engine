//! Texture prewarm requests and whether the renderer has caught up
//! (ADR 0033).
//!
//! `Renderer::prewarm` queues sources for the next render; extraction turns
//! them into upload-only primitives (`extract/prewarm.rs`). Hosts upload under
//! a per-frame budget (ADR 0020), so a draw can be skipped for a frame while
//! its texture waits, and a source can be skipped while its file still loads.
//! `Renderer::has_pending_work` folds all of that into one answer for loading
//! screens.
//!
//! The answer combines three facts, because the game asks during a frame
//! while the host's report describes the previous render:
//! - what the last extraction saw: an item or prewarm request skipped
//!   because its source was still loading;
//! - what the host reported for that render (`record_render`): deferred
//!   texture uploads, or no report at all after a failed render;
//! - this frame's prewarm requests that the last render did not upload.
//!
//! Host renderers call `record_render` after every render that extracted.

use std::collections::HashSet;

use super::extract::{mesh_prewarm, MeshPrewarm};
use super::mesh::{MeshSource, MeshWrap};
use super::{ItemId, OwnedId, RenderStats, Renderer, ResourceStatus, SpriteSource};

/// Renderer state behind `prewarm` and `has_pending_work`.
#[derive(Debug)]
pub(super) struct PendingWork {
    /// Sources queued by `prewarm` for the next extraction.
    pub(super) prewarm: Vec<SpriteSource>,
    /// Mesh sources and wraps queued by `prewarm_mesh`.
    pub(super) mesh_prewarm: Vec<(MeshSource, MeshWrap)>,
    /// Upload keys emitted by the current extraction, for deduplication.
    pub(super) prewarm_seen: HashSet<(u64, u64)>,
    /// Upload keys of the sources the last extraction prewarmed.
    pub(super) prewarmed: HashSet<(u64, u64)>,
    /// The last extraction skipped an item or prewarm request whose source
    /// was still loading.
    pub(super) waiting_on_loads: bool,
    /// The last extraction has not been reported by the host yet.
    pub(super) render_unreported: bool,
    /// The last reported render deferred texture uploads.
    pub(super) uploads_deferred: bool,
}

impl Default for PendingWork {
    fn default() -> Self {
        Self {
            prewarm: Vec::new(),
            mesh_prewarm: Vec::new(),
            prewarm_seen: HashSet::new(),
            prewarmed: HashSet::new(),
            waiting_on_loads: false,
            // Nothing has rendered yet, so nothing is owed.
            render_unreported: false,
            uploads_deferred: false,
        }
    }
}

impl PendingWork {
    /// Reset what an extraction observes, keeping allocations.
    pub(super) fn begin_extraction(&mut self) {
        self.prewarm_seen.clear();
        self.prewarmed.clear();
        self.waiting_on_loads = false;
        self.render_unreported = true;
    }
}

impl Renderer {
    /// Ask the next render to upload the textures `source` draws from, and
    /// keep them recently used, without drawing anything: its image or its
    /// atlas page, its palette page, or every tile of an image larger than
    /// the maximum texture size. Prewarming one image of an atlas uploads its
    /// whole page. Prewarm uploads take only what the frame's upload budget
    /// leaves after its real draws, which always upload (ADR 0069), so a
    /// large set takes several frames. Requests last one render: repeat them
    /// each frame of a loading screen until
    /// [`has_pending_work`](Self::has_pending_work) is false, after which
    /// the first draw of every requested source uploads nothing. A source
    /// whose image is still loading is uploaded once it arrives.
    pub fn prewarm(&mut self, source: &SpriteSource) {
        self.pending.prewarm.push(source.clone());
    }

    /// Like [`prewarm`](Self::prewarm), for what a mesh of `source` that
    /// wraps as `wrap`, with UVs within 0..=1 along any axis it clamps,
    /// samples. That can be a texture of its own: a linearly filtered image
    /// that repeats samples a copy bordered for its wrap, made and uploaded
    /// at its first draw otherwise. Prewarm each wrap a mesh may switch to,
    /// so switching while the game runs makes and uploads nothing.
    pub fn prewarm_mesh(&mut self, source: MeshSource, wrap: impl Into<MeshWrap>) {
        self.pending.mesh_prewarm.push((source, wrap.into()));
    }

    /// Whether the renderer is still catching up: an image or font that a
    /// retained item or a prewarm request uses is still loading, the last render put
    /// off a prewarm upload to a later frame, or a
    /// source prewarmed this frame has not been uploaded yet. Call it after
    /// this frame's [`prewarm`](Self::prewarm) requests; once it is false,
    /// everything those requests and the visible part of the retained scene
    /// use is on the GPU. Items outside the screen are culled and not
    /// uploaded (ADR 0046), though their loading files still count: prewarm
    /// what must show the moment it scrolls in.
    ///
    /// Sources that failed to load count as done: check asset errors
    /// separately.
    pub fn has_pending_work(&self) -> bool {
        let pending = &self.pending;
        pending.render_unreported
            || pending.uploads_deferred
            || pending.waiting_on_loads
            || pending
                .prewarm
                .iter()
                .any(|source| !self.prewarm_settled(source))
            || pending
                .mesh_prewarm
                .iter()
                .any(|&(source, wrap)| !self.mesh_prewarm_settled(source, wrap))
    }

    /// Whether the last render uploaded what a mesh prewarm request asks
    /// for, or nothing will ever draw it.
    fn mesh_prewarm_settled(&self, source: MeshSource, wrap: MeshWrap) -> bool {
        match mesh_prewarm(self, source, wrap) {
            MeshPrewarm::Ready(texture) => super::extract::upload_key(&texture)
                .is_none_or(|key| self.pending.prewarmed.contains(&key)),
            MeshPrewarm::Waiting => false,
            MeshPrewarm::Nothing => true,
        }
    }

    /// Host-facing: report the render that consumed the last extraction.
    /// Hosts call it after every render that extracted primitives; a render
    /// that failed before reporting keeps `has_pending_work` true.
    #[doc(hidden)]
    pub fn record_render(&mut self, stats: &RenderStats) {
        if self.pending.render_unreported {
            self.pending.render_unreported = false;
            self.pending.uploads_deferred = stats.deferred_texture_uploads > 0;
        }
    }

    /// The item prewarm quads carry. Real item ids start at 1.
    pub(super) fn prewarm_item(&self) -> ItemId {
        ItemId(OwnedId::new(self.owner.id(), 0))
    }

    /// Whether `source` is still loading, as opposed to ready, failed, or
    /// destroyed. Palette variants are built from decoded data, so they are
    /// never loading.
    pub(super) fn source_loading(&self, source: &SpriteSource) -> bool {
        let status = match source {
            SpriteSource::Image(image) => self.image_status(*image),
            SpriteSource::SpriteRegion(region) => self.sprite_region_status(*region),
            SpriteSource::PaletteVariant(_) => return false,
        };
        matches!(
            status,
            Ok(ResourceStatus::Loading | ResourceStatus::Installing)
        )
    }

    /// Whether the last render uploaded `source` for a prewarm request, or
    /// there is nothing to upload for it.
    fn prewarm_settled(&self, source: &SpriteSource) -> bool {
        match super::extract::prewarm_key(self, source) {
            Some(key) => self.pending.prewarmed.contains(&key),
            None => !self.source_loading(source),
        }
    }
}
