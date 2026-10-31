//! Shelf packing of sprites into fixed-size atlas pages.
//!
//! Good enough to measure page counts and fill ratios for engine-managed
//! atlases; a production packer would use skyline or max-rects.

#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub page: usize,
    pub x: u32,
    pub y: u32,
}

pub struct Packing {
    pub page_size: u32,
    pub pages: usize,
    pub placements: Vec<Placement>,
    pub used_pixels: u64,
}

impl Packing {
    pub fn fill_ratio(&self) -> f64 {
        self.used_pixels as f64 / (self.pages as f64 * f64::from(self.page_size).powi(2))
    }
}

/// Packs `(width, height)` boxes, tallest first, with `padding` pixels between
/// them so nearest sampling never bleeds a neighbour.
pub fn pack(sizes: &[(u32, u32)], page_size: u32, padding: u32) -> Packing {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&k| std::cmp::Reverse(sizes[k].1));
    let mut placements = vec![
        Placement {
            page: 0,
            x: 0,
            y: 0
        };
        sizes.len()
    ];
    let (mut page, mut x, mut y, mut shelf) = (0usize, 0u32, 0u32, 0u32);
    let mut used = 0u64;
    for k in order {
        let (w, h) = (sizes[k].0 + padding, sizes[k].1 + padding);
        assert!(
            w <= page_size && h <= page_size,
            "sprite larger than a page"
        );
        if x + w > page_size {
            x = 0;
            y += shelf;
            shelf = 0;
        }
        if y + h > page_size {
            page += 1;
            x = 0;
            y = 0;
            shelf = 0;
        }
        placements[k] = Placement { page, x, y };
        x += w;
        shelf = shelf.max(h);
        used += u64::from(sizes[k].0) * u64::from(sizes[k].1);
    }
    Packing {
        page_size,
        pages: if sizes.is_empty() { 0 } else { page + 1 },
        placements,
        used_pixels: used,
    }
}
