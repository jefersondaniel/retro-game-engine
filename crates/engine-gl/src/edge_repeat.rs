//! Repeating a frame's last column and row just past its edges, for a
//! frontend that smooths the frame as it scales it.
//!
//! A libretro frontend hands the core a framebuffer larger than its frames:
//! RetroArch's "gl" driver makes it square, a power of two on a side. The
//! frame lies at its bottom left. A smoothing frontend samples between texels,
//! so along the frame's right and top edges it mixes in the texels past them,
//! which hold the clear color: a line of that color on the screen's edge. At
//! the left and the bottom the framebuffer ends with the frame, and what the
//! frontend mixes in there is its own choice (ADR 0111).
//!
//! What a pass drew is therefore drawn again one pixel further out, once to
//! the right and once upwards, and only there ([`EdgeRepeat`]). The strips
//! repeat the edges exactly whatever was drawn, a backdrop that ends with the
//! frame included. The pixel past the corner keeps the clear color: it shows
//! faintly in the pixel or two of the screen at that corner. In a framebuffer
//! that ends with the frame the strips fall outside it and draw nothing.

use engine_core::UVec2;

use crate::state::{GlScissorRect, GlViewport};

/// One edge of a frame drawn again a pixel further out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgeRepeat {
    dx: i32,
    dy: i32,
    /// The only pixels drawn: the column or row past the edge.
    strip: GlScissorRect,
}

impl EdgeRepeat {
    /// The right and the top edge of a frame of `size` at the framebuffer's
    /// bottom left.
    pub fn of_frame(size: UVec2) -> [Self; 2] {
        let (width, height) = (size.x as i32, size.y as i32);
        [
            Self {
                dx: 1,
                dy: 0,
                strip: GlScissorRect::new(width, 0, 1, size.y),
            },
            Self {
                dx: 0,
                dy: 1,
                strip: GlScissorRect::new(0, height, size.x, 1),
            },
        ]
    }

    /// Where a pass drawn at `viewport` is drawn again.
    pub fn viewport(self, viewport: GlViewport) -> GlViewport {
        GlViewport {
            x: viewport.x + self.dx,
            y: viewport.y + self.dy,
            ..viewport
        }
    }

    /// The pixels past the edge.
    pub fn strip(self) -> GlScissorRect {
        self.strip
    }

    /// What of the strip a draw clipped to `scissor` reaches: `None` when it
    /// does not touch the edge.
    pub fn scissor(self, scissor: GlScissorRect) -> Option<GlScissorRect> {
        let moved = GlScissorRect {
            x: scissor.x + self.dx,
            y: scissor.y + self.dy,
            ..scissor
        };
        let reached = moved.intersection(self.strip);
        (!reached.is_empty()).then_some(reached)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::uvec2;

    const FRAME: UVec2 = uvec2(1280, 720);

    #[test]
    fn a_whole_frame_is_drawn_again_in_the_column_and_the_row_past_its_edges() {
        let [right, top] = EdgeRepeat::of_frame(FRAME);
        let whole = GlViewport::new(0, 0, 1280, 720);
        assert_eq!(right.viewport(whole), GlViewport::new(1, 0, 1280, 720));
        assert_eq!(top.viewport(whole), GlViewport::new(0, 1, 1280, 720));
        let clip = GlScissorRect::new(0, 0, 1280, 720);
        assert_eq!(
            right.scissor(clip),
            Some(GlScissorRect::new(1280, 0, 1, 720))
        );
        assert_eq!(top.scissor(clip), Some(GlScissorRect::new(0, 720, 1280, 1)));
    }

    #[test]
    fn a_clipped_draw_repeats_only_where_its_clip_touches_the_edge() {
        let [right, top] = EdgeRepeat::of_frame(FRAME);
        let corner = GlScissorRect::new(1000, 600, 280, 120);
        assert_eq!(
            right.scissor(corner),
            Some(GlScissorRect::new(1280, 600, 1, 120))
        );
        assert_eq!(
            top.scissor(corner),
            Some(GlScissorRect::new(1000, 720, 280, 1))
        );
        let inside = GlScissorRect::new(100, 100, 1179, 619);
        assert_eq!((right.scissor(inside), top.scissor(inside)), (None, None));
    }
}
