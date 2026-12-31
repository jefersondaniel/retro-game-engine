//! The engine's textures in GPU memory.
//!
//! Each picture the engine hands over is copied once, premultiplied, into a
//! linear texture, and again only where the engine says it changed. Indexed
//! pictures stay one byte a texel and the texture unit looks their colours
//! up (`P8`), so a character with sixty palettes is one texture.
//!
//! Two kinds of draw need a texture of their own beside the plain one: a
//! mesh that repeats a part of a texture, since the texture unit only
//! repeats whole ones, and a picture whose texels a draw edits. An edited
//! indexed picture needs only another palette. Edited texels are kept only
//! while they are drawn, as a fade makes new ones every frame.

use std::collections::HashMap;

use anyhow::{ensure, Result};
use engine_core::{
    AlphaMode, MeshWrap, RenderTexture, TextureBudget, TextureChanges, TextureFilter,
    TexturePixels, TextureWrap, UVec2, UvRect,
};

use super::context::{Gxm, Target, FRAMES_IN_FLIGHT};
use super::memory::GpuMemory;
use crate::sys::{self, check};
use crate::texels::{self, Edit, EditKey, BYTES_PER_TEXEL};

/// The widest and tallest texture the GPU samples.
pub(crate) const MAX_TEXTURE_SIZE: u32 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Source {
    Texture(u64),
    FontPage { font: u64, page: u32 },
}

/// A rectangle of texels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Region {
    /// The texels `part` covers of a picture of `size`.
    pub(crate) fn of(part: UvRect, size: UVec2) -> Self {
        let texels = |fraction: f32, side: u32| (fraction * side as f32).round() as u32;
        let x = texels(part.x, size.x).min(size.x - 1);
        let y = texels(part.y, size.y).min(size.y - 1);
        Self {
            x,
            y,
            width: texels(part.width, size.x).clamp(1, size.x - x),
            height: texels(part.height, size.y).clamp(1, size.y - y),
        }
    }

    /// With `texels` more on each side, as far as a picture of `size` has any.
    pub(crate) fn with_border(self, texels: u32, size: UVec2) -> Self {
        let (x, y) = (self.x.saturating_sub(texels), self.y.saturating_sub(texels));
        Self {
            x,
            y,
            width: (self.x + self.width + texels).min(size.x) - x,
            height: (self.y + self.height + texels).min(size.y) - y,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    source: Source,
    /// The part held, when not the whole picture.
    region: Option<Region>,
    /// How its texels relate to their alpha. Images of both kinds can share
    /// an atlas page (ADR 0062), which is then held once for each.
    alpha: AlphaMode,
    edit: Option<EditKey>,
}

/// What the kinds of `RenderTexture` have in common.
struct Picture<'a> {
    source: Source,
    revision: u64,
    size: UVec2,
    pixels: TexturePixels,
    texel_bytes: usize,
    alpha: AlphaMode,
    changes: Option<&'a TextureChanges>,
}

impl<'a> Picture<'a> {
    fn of(texture: &'a RenderTexture) -> Self {
        let alpha = texture.alpha_mode();
        match texture {
            RenderTexture::Image { snapshot, .. } => Self {
                source: Source::Texture(snapshot.id),
                revision: snapshot.revision,
                size: UVec2::new(snapshot.width, snapshot.height),
                pixels: snapshot.pixels.clone(),
                texel_bytes: BYTES_PER_TEXEL,
                alpha,
                changes: Some(&snapshot.changes),
            },
            RenderTexture::Indexed { indices, .. } => Self {
                source: Source::Texture(indices.id),
                revision: indices.revision,
                size: UVec2::new(indices.width, indices.height),
                pixels: indices.indices.clone(),
                texel_bytes: 1,
                alpha,
                changes: Some(&indices.changes),
            },
            RenderTexture::GlyphAtlas { page, .. } => Self {
                source: Source::Texture(page.id),
                revision: page.version,
                size: UVec2::new(page.width, page.height),
                pixels: page.pixels.clone().into(),
                texel_bytes: BYTES_PER_TEXEL,
                alpha,
                changes: Some(&page.changes),
            },
            RenderTexture::BitmapFontPage { page, .. } => Self {
                source: Source::FontPage {
                    font: page.font_id,
                    page: page.page_id,
                },
                revision: page.revision,
                size: UVec2::new(page.width, page.height),
                pixels: page.pixels.clone().into(),
                texel_bytes: BYTES_PER_TEXEL,
                alpha,
                changes: None,
            },
        }
    }

    fn whole(&self) -> Region {
        Region {
            x: 0,
            y: 0,
            width: self.size.x,
            height: self.size.y,
        }
    }
}

struct Entry {
    memory: GpuMemory,
    size: UVec2,
    /// Bytes from one row to the next.
    stride: usize,
    revision: u64,
    /// The last frame that drew from it, or uploaded it.
    used: u32,
    /// Without a palette, which an indexed texture is given a draw at a time.
    words: sys::Texture,
}

/// How a draw samples its texture.
#[derive(Clone, Copy)]
pub(crate) struct Sampling {
    pub filter: TextureFilter,
    pub wrap: MeshWrap,
}

/// What a frame uploaded.
#[derive(Default, Clone, Copy)]
pub(crate) struct Uploads {
    pub count: u32,
    pub bytes: u64,
}

impl Uploads {
    fn add(&mut self, bytes: u64) {
        self.count += 1;
        self.bytes += bytes;
    }
}

/// The texels of a picture that edited copies are made from, held while any
/// is drawn and for [`EDIT_SOURCE_FRAMES`] after: a fade makes one at every step, and the game may have to decode
/// a file for the texels (`ImageData::made_again_by`).
struct EditSource {
    pixels: TexturePixels,
    /// The last frame that drew an edited copy.
    used: u32,
}

#[derive(Default)]
pub(crate) struct Textures {
    entries: HashMap<Key, Entry>,
    /// Only of pictures whose texels aren't in memory anyway.
    edit_sources: HashMap<Source, EditSource>,
    /// Freed by the game, waiting for the GPU to be done with them.
    retired: Vec<Entry>,
    resident_bytes: u64,
    pub uploads: Uploads,
    /// Those of them that were edited texels, which a fade makes every frame.
    pub edited_uploads: Uploads,
}

impl Textures {
    pub(crate) fn resident_bytes(&self) -> u64 {
        self.resident_bytes
    }

    /// The control words of `texture`, uploaded or brought up to date first
    /// if it has to be. `part` is the part to hold as a texture of its own,
    /// when not the whole picture.
    pub(crate) fn resident(
        &mut self,
        gxm: &Gxm,
        frame: u32,
        texture: &RenderTexture,
        part: Option<Region>,
        edit: Option<Edit>,
        sampling: Sampling,
    ) -> Result<sys::Texture> {
        let mut picture = Picture::of(texture);
        // Indexed pictures are edited in their palette.
        let edit = edit.filter(|_| picture.texel_bytes == BYTES_PER_TEXEL);
        if edit.is_some() && picture.pixels.in_memory().is_none() {
            let source = self
                .edit_sources
                .entry(picture.source)
                .or_insert_with(|| EditSource {
                    pixels: picture.pixels.kept_in_memory(),
                    used: frame,
                });
            source.used = frame;
            picture.pixels = source.pixels.clone();
        } else if let Some(source) = self.edit_sources.get(&picture.source) {
            // The fade just ended: its pixels are still here for the plain copy.
            picture.pixels = source.pixels.clone();
        }
        let region = part.filter(|part| *part != picture.whole());
        let key = Key {
            source: picture.source,
            region,
            alpha: picture.alpha,
            edit: edit.map(Edit::key),
        };
        let area = region.unwrap_or_else(|| picture.whole());
        // An atlas page grows under the same id: it needs new memory then, and
        // the GPU may still be reading the old.
        let size = UVec2::new(area.width, area.height);
        let outgrown = self.entries.get(&key).is_some_and(|held| held.size != size);
        if let Some(entry) = outgrown.then(|| self.entries.remove(&key)).flatten() {
            self.resident_bytes -= entry.memory.size() as u64;
            self.retired.push(entry);
        }
        if !self.entries.contains_key(&key) {
            let entry = self.allocate(gxm, frame, &picture, area)?;
            self.resident_bytes += entry.memory.size() as u64;
            self.entries.insert(key, entry);
        }
        let entry = self.entries.get_mut(&key).expect("inserted above");
        if entry.revision != picture.revision {
            // A frame still being drawn may be reading it. The engine writes
            // pages rarely (a new glyph, a new picture), so waiting for the
            // GPU costs less than a second copy of every page would.
            if entry.revision != NEVER_WRITTEN && entry.used > gxm.drawn_through() {
                gxm.wait_idle();
            }
            let bytes = entry.update(&picture, area, region.is_some(), edit);
            self.uploads.add(bytes);
            if edit.is_some() {
                self.edited_uploads.add(bytes);
            }
        }
        entry.used = frame;
        sampled(entry.words, sampling)
    }

    /// The engine's ids of the textures `frame` drew from.
    pub(crate) fn drawn_in(&self, frame: u32, into: &mut Vec<u64>) {
        into.clear();
        for (key, entry) in &self.entries {
            if let (Source::Texture(id), true) = (key.source, entry.used == frame) {
                into.push(id);
            }
        }
    }

    /// The bytes `resident` would copy to have `texture`, or `part` of it,
    /// ready.
    pub(crate) fn upload_bytes(&self, texture: &RenderTexture, part: Option<Region>) -> u64 {
        let picture = Picture::of(texture);
        let region = part.filter(|part| *part != picture.whole());
        let area = region.unwrap_or_else(|| picture.whole());
        let area = UVec2::new(area.width, area.height);
        let key = Key {
            source: picture.source,
            region,
            alpha: picture.alpha,
            edit: None,
        };
        let bytes = |width: u32, height: u32| {
            u64::from(width) * u64::from(height) * picture.texel_bytes as u64
        };
        let held = self
            .entries
            .get(&key)
            .filter(|entry| entry.size == area)
            .map(|entry| entry.revision);
        if held == Some(picture.revision) {
            return 0;
        }
        held.filter(|revision| *revision != NEVER_WRITTEN)
            .filter(|_| region.is_none())
            .and_then(|revision| picture.changes?.since(revision))
            .map_or_else(
                || bytes(area.x, area.y),
                |rects| rects.map(|rect| bytes(rect.width, rect.height)).sum(),
            )
    }

    fn allocate(
        &mut self,
        gxm: &Gxm,
        frame: u32,
        picture: &Picture<'_>,
        area: Region,
    ) -> Result<Entry> {
        let size = UVec2::new(area.width, area.height);
        ensure!(
            size.min_element() > 0 && size.max_element() <= MAX_TEXTURE_SIZE,
            "a texture of {}x{} cannot be drawn: the GPU takes 1 to {MAX_TEXTURE_SIZE} a side",
            size.x,
            size.y
        );
        let stride = size.x.next_multiple_of(Target::ROW_STEP) as usize * picture.texel_bytes;
        let bytes = stride * size.y as usize;
        let memory = match GpuMemory::for_texture(bytes) {
            Ok(memory) => memory,
            Err(_) => {
                // Full: give up everything this frame has not drawn yet.
                gxm.wait_idle();
                self.retired.retain(|entry| entry.used == frame);
                self.evict_unless(|_, entry| entry.used == frame);
                GpuMemory::for_texture(bytes)?
            }
        };
        let format = if picture.texel_bytes == 1 {
            sys::TEXTURE_FORMAT_P8
        } else {
            sys::TEXTURE_FORMAT_RGBA8
        };
        Ok(Entry {
            words: linear_texture(&memory, format, size)?,
            memory,
            size,
            stride,
            revision: NEVER_WRITTEN,
            used: frame,
        })
    }

    fn evict_unless(&mut self, keep: impl Fn(&Key, &Entry) -> bool) {
        let resident = &mut self.resident_bytes;
        self.entries.retain(|key, entry| {
            let keep = keep(key, entry);
            if !keep {
                *resident -= entry.memory.size() as u64;
            }
            keep
        });
    }

    /// Free the textures the game let go of.
    pub(crate) fn release(&mut self, ids: &[u64]) {
        if ids.is_empty() {
            return;
        }
        let released = |source: &Source| match source {
            // A bitmap font's id stands for all of its pages.
            Source::Texture(id) | Source::FontPage { font: id, .. } => ids.contains(id),
        };
        self.edit_sources.retain(|source, _| !released(source));
        for (_, entry) in self.entries.extract_if(|key, _| released(&key.source)) {
            self.resident_bytes -= entry.memory.size() as u64;
            self.retired.push(entry);
        }
    }

    /// Free what the GPU is done with, edited texels no longer drawn, and
    /// the least recently drawn textures beyond the game's budget. Called
    /// before `frame` draws.
    pub(crate) fn collect(&mut self, frame: u32, budget: TextureBudget) {
        self.uploads = Uploads::default();
        self.edited_uploads = Uploads::default();
        self.retired.retain(|entry| in_flight(entry.used, frame));
        self.evict_unless(|key, entry| key.edit.is_none() || in_flight(entry.used, frame));
        self.edit_sources
            .retain(|_, source| source.used + EDIT_SOURCE_FRAMES > frame);
        while self.resident_bytes > budget.resident_bytes {
            let oldest = self
                .entries
                .iter()
                .filter(|(_, entry)| !in_flight(entry.used, frame))
                .min_by_key(|(_, entry)| entry.used)
                .map(|(key, _)| *key);
            let Some(entry) = oldest.and_then(|key| self.entries.remove(&key)) else {
                return;
            };
            self.resident_bytes -= entry.memory.size() as u64;
        }
    }
}

/// How long the texels of a picture stay held after its last edited copy was
/// drawn: a second, so that a picture that flashes doesn't have them made at
/// every flash.
const EDIT_SOURCE_FRAMES: u32 = 60;

/// The revision of a texture nothing was copied to yet.
const NEVER_WRITTEN: u64 = u64::MAX;

/// Whether the GPU may still read what `used` drew from, while `frame` is
/// being put together.
fn in_flight(used: u32, frame: u32) -> bool {
    used + FRAMES_IN_FLIGHT as u32 > frame
}

impl Entry {
    /// Copy `picture`'s texels in: only what changed when it can tell.
    /// Returns the bytes copied.
    fn update(
        &mut self,
        picture: &Picture<'_>,
        area: Region,
        is_part: bool,
        edit: Option<Edit>,
    ) -> u64 {
        let changed = picture
            .changes
            .filter(|_| !is_part && self.revision != NEVER_WRITTEN)
            .and_then(|changes| changes.since(self.revision));
        self.revision = picture.revision;
        match changed {
            Some(rects) => {
                let mut bytes = 0;
                for rect in rects {
                    let rect = Region {
                        x: rect.x,
                        y: rect.y,
                        width: rect.width,
                        height: rect.height,
                    };
                    bytes += self.copy(picture, rect, UVec2::new(rect.x, rect.y), edit);
                }
                bytes
            }
            None => self.copy(picture, area, UVec2::ZERO, edit),
        }
    }

    /// Copy the texels of `from` in `picture` to `to` here.
    fn copy(&mut self, picture: &Picture<'_>, from: Region, to: UVec2, edit: Option<Edit>) -> u64 {
        debug_assert!(to.x + from.width <= self.size.x && to.y + from.height <= self.size.y);
        let texel = picture.texel_bytes;
        let row = from.width as usize * texel;
        let source_stride = picture.size.x as usize * texel;
        let stride = self.stride;
        let pixels = picture.pixels.read();
        let target = self.memory.bytes_mut();
        for line in 0..from.height as usize {
            let source = (from.y as usize + line) * source_stride + from.x as usize * texel;
            let at = (to.y as usize + line) * stride + to.x as usize * texel;
            let source = &pixels[source..source + row];
            let target = &mut target[at..at + row];
            if texel == 1 {
                target.copy_from_slice(source);
            } else {
                texels::convert(source, target, picture.alpha, edit);
            }
        }
        (row * from.height as usize) as u64
    }
}

/// Control words for `memory` as a texture of `size`, whose rows are
/// `Target::ROW_STEP` texels aligned.
pub(crate) fn linear_texture(memory: &GpuMemory, format: u32, size: UVec2) -> Result<sys::Texture> {
    let mut words = sys::Texture::default();
    const NO_MIPMAPS: u32 = 0;
    // SAFETY: `memory` holds the texture and outlives its use.
    check("sceGxmTextureInitLinear", unsafe {
        sys::sceGxmTextureInitLinear(
            &mut words,
            memory.base(),
            format,
            size.x,
            size.y,
            NO_MIPMAPS,
        )
    })?;
    Ok(words)
}

pub(crate) fn sampled(mut words: sys::Texture, sampling: Sampling) -> Result<sys::Texture> {
    let filter = match sampling.filter {
        TextureFilter::Nearest => sys::FILTER_POINT,
        TextureFilter::Linear => sys::FILTER_LINEAR,
    };
    let address = |wrap| match wrap {
        TextureWrap::ClampToEdge => sys::ADDRESS_CLAMP,
        TextureWrap::Repeat => sys::ADDRESS_REPEAT,
    };
    // SAFETY: each call changes the control words only.
    unsafe {
        check(
            "sceGxmTextureSetMinFilter",
            sys::sceGxmTextureSetMinFilter(&mut words, filter),
        )?;
        check(
            "sceGxmTextureSetMagFilter",
            sys::sceGxmTextureSetMagFilter(&mut words, filter),
        )?;
        check(
            "sceGxmTextureSetUAddrMode",
            sys::sceGxmTextureSetUAddrMode(&mut words, address(sampling.wrap.horizontal)),
        )?;
        check(
            "sceGxmTextureSetVAddrMode",
            sys::sceGxmTextureSetVAddrMode(&mut words, address(sampling.wrap.vertical)),
        )?;
    }
    Ok(words)
}
