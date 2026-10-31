//! Texture residency simulation over replayed animations.
//!
//! Two players play random actions from the set for `frames` frames (one
//! animation tick per frame); player 1 uses palette 0 and player 2 palette 1, like a
//! mirror match. Each frame draws one sprite per player. A "unit" is what one
//! GPU texture holds: a palette variant, a shared index texture, or an atlas
//! page. Policies decide which units stay resident between frames.

use std::collections::HashMap;

use crate::atlas::Packing;
use crate::sprites::{Frame, Random, SpriteSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Storage {
    /// Today: RGBA8 of the full sprite box, one texture per (sprite, palette).
    RgbaBox,
    /// RGBA8 cropped to opaque pixels, one texture per (sprite, palette).
    RgbaTrim,
    /// 8-bit indices cropped, one texture per sprite shared by all palettes.
    Index8Trim,
    /// Trimmed RGBA8 sprites packed in pages, one page set per palette.
    AtlasRgba,
    /// Trimmed index sprites packed in pages shared by all palettes.
    AtlasIndex8,
}

impl Storage {
    pub const ALL: [Storage; 5] = [
        Storage::RgbaBox,
        Storage::RgbaTrim,
        Storage::Index8Trim,
        Storage::AtlasRgba,
        Storage::AtlasIndex8,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Storage::RgbaBox => "rgba8 box (today)",
            Storage::RgbaTrim => "rgba8 trimmed",
            Storage::Index8Trim => "index8 trimmed",
            Storage::AtlasRgba => "rgba8 atlas",
            Storage::AtlasIndex8 => "index8 atlas",
        }
    }

    pub fn uses_palette_lookup(self) -> bool {
        matches!(self, Storage::Index8Trim | Storage::AtlasIndex8)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Policy {
    /// Evict a unit not drawn for more than this many frames (engine today: 2).
    FrameGrace(u64),
    /// Keep units until the total exceeds the budget, then evict least
    /// recently drawn ones.
    ByteBudget(u64),
}

impl Policy {
    pub fn name(self) -> String {
        match self {
            Policy::FrameGrace(n) => format!("grace {n} frames"),
            Policy::ByteBudget(b) => format!("LRU {} MiB", b >> 20),
        }
    }
}

pub struct Outcome {
    pub uploads: u64,
    pub uploaded_bytes: u64,
    pub worst_frame_bytes: u64,
    pub peak_resident: u64,
}

/// Which sprite each player shows on each frame.
pub fn timeline(set: &SpriteSet, frames: usize, seed: u64) -> Vec<[Option<usize>; 2]> {
    let playable: Vec<&Vec<Frame>> = set
        .actions
        .iter()
        .filter(|a| a.iter().any(|f| f.sprite.is_some()))
        .collect();
    let mut rng = Random::new(seed);
    let mut players: Vec<(Vec<Frame>, usize, u32)> = (0..2)
        .map(|_| (playable[rng.below(playable.len())].clone(), 0, 0))
        .collect();
    let mut out = Vec::with_capacity(frames);
    for _ in 0..frames {
        let mut shown = [None; 2];
        for (slot, (action, frame, tick)) in players.iter_mut().enumerate() {
            shown[slot] = action[*frame].sprite;
            *tick += 1;
            if *tick >= action[*frame].ticks {
                *tick = 0;
                *frame += 1;
                if *frame >= action.len() {
                    *action = playable[rng.below(playable.len())].clone();
                    *frame = 0;
                }
            }
        }
        out.push(shown);
    }
    out
}

pub struct Units<'a> {
    pub storage: Storage,
    pub box_area: Vec<u64>,
    pub trim_area: Vec<u64>,
    pub packing: &'a Packing,
}

impl Units<'_> {
    /// (unit key, bytes) for drawing `sprite` with `palette`.
    fn unit(&self, sprite: usize, palette: usize) -> ((usize, usize), u64) {
        let page_bytes = u64::from(self.packing.page_size).pow(2);
        let page = self.packing.placements[sprite].page;
        match self.storage {
            Storage::RgbaBox => ((sprite, palette), 4 * self.box_area[sprite]),
            Storage::RgbaTrim => ((sprite, palette), 4 * self.trim_area[sprite]),
            Storage::Index8Trim => ((sprite, 0), self.trim_area[sprite]),
            Storage::AtlasRgba => ((page, palette), 4 * page_bytes),
            Storage::AtlasIndex8 => ((page, 0), page_bytes),
        }
    }
}

pub fn simulate(units: &Units, policy: Policy, timeline: &[[Option<usize>; 2]]) -> Outcome {
    // unit -> (bytes, last frame drawn)
    let mut resident: HashMap<(usize, usize), (u64, u64)> = HashMap::new();
    let mut total = 0u64;
    let mut outcome = Outcome {
        uploads: 0,
        uploaded_bytes: 0,
        worst_frame_bytes: 0,
        peak_resident: 0,
    };
    for (frame, shown) in timeline.iter().enumerate() {
        let frame = frame as u64;
        let mut frame_bytes = 0;
        for (palette, sprite) in shown.iter().enumerate() {
            let Some(sprite) = *sprite else { continue };
            let (key, bytes) = units.unit(sprite, palette);
            match resident.get_mut(&key) {
                Some(entry) => entry.1 = frame,
                None => {
                    resident.insert(key, (bytes, frame));
                    total += bytes;
                    outcome.uploads += 1;
                    outcome.uploaded_bytes += bytes;
                    frame_bytes += bytes;
                }
            }
        }
        outcome.worst_frame_bytes = outcome.worst_frame_bytes.max(frame_bytes);
        outcome.peak_resident = outcome.peak_resident.max(total);
        match policy {
            Policy::FrameGrace(grace) => resident.retain(|_, (bytes, last)| {
                let keep = frame - *last <= grace;
                if !keep {
                    total -= *bytes;
                }
                keep
            }),
            Policy::ByteBudget(budget) => {
                while total > budget {
                    let Some((&key, &(bytes, _))) = resident
                        .iter()
                        .filter(|(_, (_, last))| *last < frame)
                        .min_by_key(|(_, (_, last))| *last)
                    else {
                        break;
                    };
                    resident.remove(&key);
                    total -= bytes;
                }
            }
        }
    }
    outcome
}
