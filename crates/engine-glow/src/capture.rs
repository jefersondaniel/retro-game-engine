//! Optional framebuffer readback used by host diagnostics, never the frame path.
use engine_core::UVec2;
use glow::HasContext;

pub(super) fn capture_rgba8(gl: &glow::Context, size: UVec2) -> anyhow::Result<Vec<u8>> {
    let mut pixels = vec![0u8; checked_capture_rgba8_len(size)?];
    unsafe {
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
        if !gl.version().is_embedded || gl.version().major >= 3 {
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
            gl.pixel_store_i32(glow::PACK_ROW_LENGTH, 0);
            gl.pixel_store_i32(glow::PACK_SKIP_PIXELS, 0);
            gl.pixel_store_i32(glow::PACK_SKIP_ROWS, 0);
        }
        gl.read_pixels(
            0,
            0,
            size.x as i32,
            size.y as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(Some(&mut pixels)),
        );
        crate::upload::check_error(gl.get_error(), "OpenGL capture read_pixels")?;
    }
    flip_rgba8_rows_to_top_left_origin(&mut pixels, size)?;
    Ok(pixels)
}

fn checked_capture_rgba8_len(size: UVec2) -> anyhow::Result<usize> {
    (size.x as usize)
        .checked_mul(size.y as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| {
            anyhow::anyhow!(
                "OpenGL RGBA8 capture byte length overflowed for {}x{}",
                size.x,
                size.y
            )
        })
}

fn flip_rgba8_rows_to_top_left_origin(pixels: &mut [u8], size: UVec2) -> anyhow::Result<()> {
    let row_len = (size.x as usize)
        .checked_mul(4)
        .ok_or_else(|| anyhow::anyhow!("OpenGL RGBA8 capture row length overflowed"))?;
    let expected_len = row_len
        .checked_mul(size.y as usize)
        .ok_or_else(|| anyhow::anyhow!("OpenGL RGBA8 capture byte length overflowed"))?;
    if pixels.len() != expected_len {
        anyhow::bail!(
            "OpenGL RGBA8 capture row flip got {} bytes, expected {}",
            pixels.len(),
            expected_len
        );
    }

    for top in 0..(size.y as usize / 2) {
        let bottom = size.y as usize - 1 - top;
        let top_offset = top * row_len;
        let bottom_offset = bottom * row_len;
        for byte in 0..row_len {
            pixels.swap(top_offset + byte, bottom_offset + byte);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_rgba8_byte_length_is_checked() {
        assert_eq!(
            checked_capture_rgba8_len(UVec2::new(320, 180)).unwrap(),
            230_400
        );

        let error = checked_capture_rgba8_len(UVec2::new(u32::MAX, u32::MAX))
            .expect_err("oversized capture dimensions should overflow");
        assert!(error.to_string().contains("overflowed"));
    }

    #[test]
    fn capture_rgba8_rows_are_flipped_to_top_left_origin() {
        let mut pixels = vec![1, 0, 0, 255, 2, 0, 0, 255, 3, 0, 0, 255, 4, 0, 0, 255];

        flip_rgba8_rows_to_top_left_origin(&mut pixels, UVec2::new(2, 2)).unwrap();

        assert_eq!(
            pixels,
            vec![3, 0, 0, 255, 4, 0, 0, 255, 1, 0, 0, 255, 2, 0, 0, 255,]
        );
    }

    #[test]
    fn capture_rgba8_row_flip_rejects_mismatched_buffers() {
        let mut pixels = vec![0; 12];
        let error = flip_rgba8_rows_to_top_left_origin(&mut pixels, UVec2::new(2, 2))
            .expect_err("mismatched capture buffers should fail");

        assert!(error.to_string().contains("row flip got 12 bytes"));
    }
}
