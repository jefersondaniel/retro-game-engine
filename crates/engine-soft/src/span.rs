//! The pixel loops: one row of source pixels blended into one row of the frame.
//!
//! Every pixel is four bytes, R, G, B, A. The frame holds premultiplied colour,
//! as the GL targets do (ADR 0032). Each loop walks two contiguous byte rows and
//! does only 16-bit integer work per channel, with no branch per pixel: that is
//! the shape the compiler turns into NEON on the `thumbv7neon` targets, the only
//! way 32-bit ARM gets SIMD on stable Rust (ADR 0089). Keep it that way when
//! changing a loop, and check the machine code afterwards.
//!
//! What belongs elsewhere: choosing texels (`source.rs`), tints and colour
//! transforms (`shade.rs`), which pixels a quad covers (`quad.rs`).

/// `round(t / 255)` for `t <= 255 * 255`, without a division.
#[inline(always)]
fn div255(t: u16) -> u8 {
    let t = t + 128;
    ((t + (t >> 8)) >> 8) as u8
}

/// How a premultiplied source row combines with the frame (the blend
/// functions of `engine_gl::lower_blend`). Alpha is `As + Ad·(1 − As)` for
/// every mode but `Replace`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Combine {
    /// `BlendMode::None`: the source replaces the frame.
    Replace,
    /// `Cs + Cd·(1 − As)`: `Alpha` and `AlphaSrcDst`.
    Over,
    /// `Cs + Cd`.
    Add,
    /// `Cd − Cs`.
    Subtract,
    /// `Cs·Cd + Cd·(1 − As)`.
    Multiply,
}

/// Fill a row with one pixel.
pub(crate) fn fill(dst: &mut [u8], pixel: [u8; 4]) {
    for d in dst.chunks_exact_mut(4) {
        d.copy_from_slice(&pixel);
    }
}

/// Straight-alpha source over the frame: `S·a + D·(1 − a)`. The untinted
/// `Alpha` draw of a straight image, which is most sprites and all text.
pub(crate) fn over_straight(dst: &mut [u8], src: &[u8]) {
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        let a = s[3] as u16;
        let keep = 255 - a;
        d[0] = div255(s[0] as u16 * a + d[0] as u16 * keep);
        d[1] = div255(s[1] as u16 * a + d[1] as u16 * keep);
        d[2] = div255(s[2] as u16 * a + d[2] as u16 * keep);
        d[3] = div255(255 * a + d[3] as u16 * keep);
    }
}

/// `over_straight` with the source row read right to left: a 1:1 sprite
/// mirrored horizontally.
pub(crate) fn over_straight_reversed(dst: &mut [u8], src: &[u8]) {
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4).rev()) {
        let a = s[3] as u16;
        let keep = 255 - a;
        d[0] = div255(s[0] as u16 * a + d[0] as u16 * keep);
        d[1] = div255(s[1] as u16 * a + d[1] as u16 * keep);
        d[2] = div255(s[2] as u16 * a + d[2] as u16 * keep);
        d[3] = div255(255 * a + d[3] as u16 * keep);
    }
}

/// A premultiplied source row combined with the frame. Colour above alpha in
/// the source is clamped to it, as the shader does.
pub(crate) fn combine_premultiplied(dst: &mut [u8], src: &[u8], combine: Combine) {
    match combine {
        Combine::Replace => dst.copy_from_slice(src),
        Combine::Over => {
            for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                let a = s[3];
                let keep = 255 - a as u16;
                d[0] = s[0].min(a) + div255(d[0] as u16 * keep);
                d[1] = s[1].min(a) + div255(d[1] as u16 * keep);
                d[2] = s[2].min(a) + div255(d[2] as u16 * keep);
                d[3] = a + div255(d[3] as u16 * keep);
            }
        }
        Combine::Add => {
            for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                let keep = 255 - s[3] as u16;
                d[0] = d[0].saturating_add(s[0]);
                d[1] = d[1].saturating_add(s[1]);
                d[2] = d[2].saturating_add(s[2]);
                d[3] = s[3] + div255(d[3] as u16 * keep);
            }
        }
        Combine::Subtract => {
            for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                let keep = 255 - s[3] as u16;
                d[0] = d[0].saturating_sub(s[0]);
                d[1] = d[1].saturating_sub(s[1]);
                d[2] = d[2].saturating_sub(s[2]);
                d[3] = s[3] + div255(d[3] as u16 * keep);
            }
        }
        Combine::Multiply => {
            for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                let a = s[3];
                let keep = 255 - a as u16;
                // Cs·Cd + Cd·(1 − As) = Cd·(Cs + 1 − As), and Cs <= As.
                d[0] = div255(d[0] as u16 * (s[0].min(a) as u16 + keep));
                d[1] = div255(d[1] as u16 * (s[1].min(a) as u16 + keep));
                d[2] = div255(d[2] as u16 * (s[2].min(a) as u16 + keep));
                d[3] = a + div255(d[3] as u16 * keep);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(byte: u8) -> f32 {
        byte as f32 / 255.0
    }

    fn close(actual: u8, expected: f32) -> bool {
        (actual as f32 - expected * 255.0).abs() <= 0.51
    }

    /// Every source and frame value against the real-number formula.
    #[test]
    fn over_straight_matches_the_blend_formula() {
        for a in 0..=255u8 {
            for s in (0..=255u8).step_by(5) {
                for d in (0..=255u8).step_by(15) {
                    let mut dst = [d, d, d, d];
                    over_straight(&mut dst, &[s, s, s, a]);
                    let alpha = unit(a);
                    let colour = unit(s) * alpha + unit(d) * (1.0 - alpha);
                    let coverage = alpha + unit(d) * (1.0 - alpha);
                    assert!(close(dst[0], colour), "s={s} a={a} d={d} got {}", dst[0]);
                    assert!(close(dst[3], coverage), "a={a} d={d} got {}", dst[3]);
                }
            }
        }
    }

    #[test]
    fn opaque_and_transparent_sources_are_exact() {
        let mut dst = [10, 20, 30, 40];
        over_straight(&mut dst, &[200, 100, 50, 255]);
        assert_eq!(dst, [200, 100, 50, 255]);
        let mut dst = [10, 20, 30, 40];
        over_straight(&mut dst, &[200, 100, 50, 0]);
        assert_eq!(dst, [10, 20, 30, 40]);
    }

    #[test]
    fn reversed_reads_the_source_right_to_left() {
        let src = [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255];
        let mut forward = [0u8; 12];
        let mut reversed = [0u8; 12];
        over_straight(&mut forward, &src);
        over_straight_reversed(&mut reversed, &src);
        assert_eq!(&reversed[0..4], &forward[8..12]);
        assert_eq!(&reversed[8..12], &forward[0..4]);
    }

    #[test]
    fn premultiplied_modes_match_their_formulas() {
        for (combine, formula) in [
            (
                Combine::Over,
                (|s, d, a| s + d * (1.0 - a)) as fn(f32, f32, f32) -> f32,
            ),
            (Combine::Add, |s, d, _| (s + d).min(1.0)),
            (Combine::Subtract, |s, d, _| (d - s).max(0.0)),
            (Combine::Multiply, |s, d, a| s * d + d * (1.0 - a)),
        ] {
            for a in (0..=255u8).step_by(3) {
                for s in (0..=a).step_by(7) {
                    for d in (0..=255u8).step_by(17) {
                        let mut dst = [d, d, d, d];
                        combine_premultiplied(&mut dst, &[s, s, s, a], combine);
                        let expected = formula(unit(s), unit(d), unit(a));
                        assert!(
                            close(dst[0], expected),
                            "{combine:?} s={s} a={a} d={d} got {}",
                            dst[0]
                        );
                        assert!(close(dst[3], unit(a) + unit(d) * (1.0 - unit(a))));
                    }
                }
            }
        }
        let mut dst = [9, 9, 9, 9];
        combine_premultiplied(&mut dst, &[1, 2, 3, 4], Combine::Replace);
        assert_eq!(dst, [1, 2, 3, 4]);
    }

    #[test]
    fn fill_writes_whole_pixels() {
        let mut row = [0u8; 12];
        fill(&mut row, [1, 2, 3, 4]);
        assert_eq!(row, [1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4]);
    }
}
