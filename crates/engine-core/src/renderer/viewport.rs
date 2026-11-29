//! Singleton logical viewport configuration and projection math.
//!
//! The renderer owns one singleton logical viewport. Host runners use this
//! module to project that logical viewport into a physical output surface and
//! to keep rendering, scissor, and pointer input math aligned without leaking
//! browser, window-system, or backend-native concepts into `engine-core`.

use glam::{ivec2, uvec2, vec2, IVec2, UVec2, Vec2};

use super::{Color, RenderClipRect};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Projection {
    /// Preserve aspect ratio and center the full logical scene, leaving bars when needed.
    #[default]
    Letterbox,
    /// Use the largest whole-number scale that fits, falling back to fractional letterbox below 1x.
    IntegerScale,
    /// Fill the physical output, allowing unequal X/Y scale and aspect-ratio distortion.
    Stretch,
}

/// Where hosts rasterize the scene (ADR 0040).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RenderResolution {
    /// Draw straight to the output at its physical resolution: rotated,
    /// scaled, and fractionally placed sprites and TrueType text stay smooth
    /// on large displays.
    #[default]
    Output,
    /// Draw at the logical size into an offscreen image, then scale that
    /// image to the output with nearest filtering, as low-resolution games
    /// did. Every host then shows the same pixels (libretro ignores this and
    /// draws at its own output size, which is the logical size unless the
    /// screen is smaller or a core option caps it, ADR 0100). Pair with
    /// `Projection::IntegerScale` for evenly sized pixels.
    Logical,
    /// Draw into an offscreen image, like `Logical`, but never with more
    /// pixels than the output shows: a screen smaller than the logical size
    /// sets the image's size. Larger screens get `Logical`'s image, scaled
    /// up; smaller ones an image copied 1:1 (ADR 0049).
    LogicalCapped,
}

/// How each frame starts (ADR 0060). It plays the part of the clear mode
/// of Godot's `SubViewport`: a game that leaves trails, or builds a picture
/// over several frames, stops clearing; everything else keeps the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ClearMode {
    /// Every frame starts from the clear color.
    #[default]
    Always,
    /// Every frame starts from the pixels of the frame before, and draws
    /// over them. Hosts promise nothing about what a screen keeps between
    /// frames, so the frame is drawn into an offscreen image the host keeps,
    /// then copied to the output. The first `Never` frame draws over the
    /// frame before it when that frame was drawn into the image too: always
    /// under `RenderResolution::Logical` and `LogicalCapped` on native hosts,
    /// and everywhere while the game asks for `FrameImage::Kept`. The web
    /// host draws a cleared frame at those resolutions straight onto the
    /// canvas when the image would only be copied 1:1 (ADR 0084), and
    /// `Output` and libretro keep no image for cleared frames, except
    /// libretro frames drawn larger than the frame and scaled down (core
    /// option "Output quality", ADR 0101). Else the image
    /// starts from the clear color. The clear color still fills the bars
    /// around the image.
    Never,
}

/// Whether frames that are cleared are drawn into the offscreen image the
/// host keeps (ADR 0060). It matters where cleared frames don't go through
/// an image: `Output`, libretro frames drawn at their own size (all but
/// those "Output quality" draws larger, ADR 0101), and the web host at the
/// logical resolutions when the image would only be copied 1:1 (ADR 0084). There, the frames
/// before the first `ClearMode::Never` frame are kept only under `Kept`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FrameImage {
    /// Cleared frames go straight to the output where the render resolution
    /// allows; only `ClearMode::Never` frames are drawn into the image.
    #[default]
    WhenNeeded,
    /// Every frame is drawn into the image and kept, so a game that is about
    /// to stop clearing keeps the frames before it on every host. Where the
    /// render resolution has no image, this costs the image and one copy to
    /// the output each frame.
    Kept,
}

/// How hosts scale the offscreen image onto the output, for the render
/// resolutions that have one. The web host passes it to the browser as the
/// canvas's `image-rendering` while it lets the compositor do that scaling
/// (ADR 0084).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PresentFilter {
    /// Hard pixels. A fractional scale gives uneven pixel sizes.
    #[default]
    Nearest,
    /// Even, soft pixels: each output pixel blends the nearest four.
    Linear,
}

/// A color change applied to the whole picture as hosts show it, after
/// every layer drew (ADR 0060): each channel of the offscreen image is
/// multiplied by `multiply`, then `add` is added and the result clamped to
/// zero through one. It changes only what is shown, never the image itself,
/// so a frame shown again (`Renderer::repeat_frame`) under the identity shows
/// the image as it was drawn. Alpha is untouched.
///
/// It is applied in the copy that already brings the image to the output, so
/// it adds no image or pass there: the copy multiplies and adds with two
/// uniforms, under the identity too. Hosts that would draw straight to the
/// output keep an image, and copy it each frame, while it is not the
/// identity (`Renderer::required_frame_image`); back at the identity they
/// draw straight to the output again, and the image stays allocated.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PresentColor {
    multiply: Color,
    add: Color,
}

impl PresentColor {
    /// Shows the picture as it was drawn. The default.
    pub const fn identity() -> Self {
        Self {
            multiply: Color::WHITE,
            add: Color::BLACK,
        }
    }

    /// Multiplies every shown channel by `color`'s, its alpha unused.
    pub const fn tint(color: Color) -> Self {
        Self {
            multiply: color,
            add: Color::BLACK,
        }
    }

    /// Adds `color`'s channels after the multiply, its alpha unused.
    pub const fn add(mut self, color: Color) -> Self {
        self.add = color;
        self
    }

    /// The color every shown channel is multiplied by.
    pub const fn multiply_color(self) -> Color {
        self.multiply
    }

    /// The color added after the multiply.
    pub const fn add_color(self) -> Color {
        self.add
    }

    /// Whether this changes nothing.
    pub fn is_identity(self) -> bool {
        let Self { multiply, add } = self;
        (multiply.r, multiply.g, multiply.b) == (1.0, 1.0, 1.0)
            && (add.r, add.g, add.b) == (0.0, 0.0, 0.0)
    }
}

impl Default for PresentColor {
    fn default() -> Self {
        Self::identity()
    }
}

/// Singleton logical viewport and host projection intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewportConfig {
    /// Logical game-space size in pixels/units.
    pub size: UVec2,
    /// Host-owned fit policy for presenting the logical scene.
    pub projection: Projection,
}

impl Default for ViewportConfig {
    fn default() -> Self {
        Self {
            size: UVec2::new(640, 480),
            projection: Projection::Letterbox,
        }
    }
}

impl ViewportConfig {
    pub const fn letterbox(size: UVec2) -> Self {
        Self {
            size,
            projection: Projection::Letterbox,
        }
    }

    pub const fn integer_scale(size: UVec2) -> Self {
        Self {
            size,
            projection: Projection::IntegerScale,
        }
    }

    pub const fn stretch(size: UVec2) -> Self {
        Self {
            size,
            projection: Projection::Stretch,
        }
    }

    pub const fn with_size(mut self, size: UVec2) -> Self {
        self.size = size;
        self
    }

    pub const fn with_projection(mut self, projection: Projection) -> Self {
        self.projection = projection;
        self
    }

    pub fn fit_to_physical_output(self, physical_output_size: UVec2) -> ProjectionFit {
        if self.size.x == 0
            || self.size.y == 0
            || physical_output_size.x == 0
            || physical_output_size.y == 0
        {
            return ProjectionFit::empty(physical_output_size);
        }

        match self.projection {
            Projection::Letterbox => self.letterbox_fit(physical_output_size),
            Projection::IntegerScale => self.integer_scale_fit(physical_output_size),
            Projection::Stretch => ProjectionFit {
                physical_output_size,
                content_origin_physical: IVec2::ZERO,
                content_size_physical: physical_output_size,
                logical_to_physical_scale: vec2(
                    physical_output_size.x as f32 / self.size.x as f32,
                    physical_output_size.y as f32 / self.size.y as f32,
                ),
            },
        }
    }

    /// The projection fit of the offscreen image a frame is drawn into for
    /// this output, whose physical size is the image's size. `None` when the
    /// frame goes straight to the output. It always fills the image: bars
    /// belong to the output. `Output` has an image only under
    /// `FrameImage::Kept`, which `Renderer::required_frame_image` gives while
    /// frames aren't cleared: the size the frame covers on the output, copied
    /// 1:1.
    pub fn offscreen_fit(
        self,
        resolution: RenderResolution,
        frame_image: FrameImage,
        physical_output_size: UVec2,
    ) -> Option<ProjectionFit> {
        let image_size = match resolution {
            RenderResolution::Output => match frame_image {
                FrameImage::WhenNeeded => return None,
                FrameImage::Kept => self
                    .fit_to_physical_output(physical_output_size)
                    .content_size_physical
                    .max(UVec2::ONE),
            },
            RenderResolution::Logical => self.size,
            RenderResolution::LogicalCapped => self
                .size
                .min(
                    self.fit_to_physical_output(physical_output_size)
                        .content_size_physical,
                )
                .max(UVec2::ONE),
        };
        Some(
            self.with_projection(Projection::Stretch)
                .fit_to_physical_output(image_size),
        )
    }

    fn letterbox_fit(self, physical_output_size: UVec2) -> ProjectionFit {
        let width_limited = (physical_output_size.x as u64) * (self.size.y as u64)
            <= (physical_output_size.y as u64) * (self.size.x as u64);
        let content_size_physical = if width_limited {
            let scale = physical_output_size.x as f32 / self.size.x as f32;
            uvec2(
                physical_output_size.x,
                (self.size.y as f32 * scale).round().max(1.0) as u32,
            )
        } else {
            let scale = physical_output_size.y as f32 / self.size.y as f32;
            uvec2(
                (self.size.x as f32 * scale).round().max(1.0) as u32,
                physical_output_size.y,
            )
        };
        ProjectionFit::centered(self.size, physical_output_size, content_size_physical)
    }

    fn integer_scale_fit(self, physical_output_size: UVec2) -> ProjectionFit {
        let integer_scale =
            (physical_output_size.x / self.size.x).min(physical_output_size.y / self.size.y);
        if integer_scale == 0 {
            return self.letterbox_fit(physical_output_size);
        }

        let content_size_physical = self.size * integer_scale;
        ProjectionFit::centered(self.size, physical_output_size, content_size_physical)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvalidLogicalViewport {
    #[error("logical viewport size must have width and height > 0, got {width}x{height}")]
    ZeroSize { width: u32, height: u32 },
    #[error(
        "logical viewport size {width}x{height} exceeds host maximum {max_width}x{max_height}"
    )]
    ExceedsMaximum {
        width: u32,
        height: u32,
        max_width: u32,
        max_height: u32,
    },
}

pub(crate) fn validate_logical_viewport(
    viewport: ViewportConfig,
    max_logical_viewport_size: UVec2,
) -> Result<(), InvalidLogicalViewport> {
    if viewport.size.x == 0 || viewport.size.y == 0 {
        return Err(InvalidLogicalViewport::ZeroSize {
            width: viewport.size.x,
            height: viewport.size.y,
        });
    }
    if viewport.size.x > max_logical_viewport_size.x
        || viewport.size.y > max_logical_viewport_size.y
    {
        return Err(InvalidLogicalViewport::ExceedsMaximum {
            width: viewport.size.x,
            height: viewport.size.y,
            max_width: max_logical_viewport_size.x,
            max_height: max_logical_viewport_size.y,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectionFit {
    /// Physical output/backing-store size the fit was computed for.
    pub physical_output_size: UVec2,
    /// Top-left content origin in y-down physical output coordinates.
    pub content_origin_physical: IVec2,
    /// Content size in physical output pixels.
    pub content_size_physical: UVec2,
    /// Logical-to-physical scale for X/Y axes.
    pub logical_to_physical_scale: Vec2,
}

impl ProjectionFit {
    fn empty(physical_output_size: UVec2) -> Self {
        Self {
            physical_output_size,
            content_origin_physical: IVec2::ZERO,
            content_size_physical: UVec2::ZERO,
            logical_to_physical_scale: Vec2::ZERO,
        }
    }

    fn centered(
        logical_size: UVec2,
        physical_output_size: UVec2,
        content_size_physical: UVec2,
    ) -> Self {
        let origin = ivec2(
            ((physical_output_size.x as i32 - content_size_physical.x as i32) / 2).max(0),
            ((physical_output_size.y as i32 - content_size_physical.y as i32) / 2).max(0),
        );
        Self {
            physical_output_size,
            content_origin_physical: origin,
            content_size_physical,
            logical_to_physical_scale: vec2(
                content_size_physical.x as f32 / logical_size.x as f32,
                content_size_physical.y as f32 / logical_size.y as f32,
            ),
        }
    }

    pub fn is_empty(self) -> bool {
        self.content_size_physical.x == 0 || self.content_size_physical.y == 0
    }

    pub fn content_rect_physical(self) -> PhysicalScissorRect {
        PhysicalScissorRect {
            x: self.content_origin_physical.x,
            y: self.content_origin_physical.y,
            width: self.content_size_physical.x,
            height: self.content_size_physical.y,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PresentationRect {
    /// Top-left presentation origin in host presentation coordinates.
    pub origin_presentation: Vec2,
    /// Presentation size in host presentation units.
    pub size_presentation: Vec2,
}

/// Host pointer input for projecting presentation coordinates into logical space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerProjectionInput {
    /// Pointer position in host presentation coordinates.
    pub presentation_position: Vec2,
    /// Current presentation rectangle for the output surface.
    pub presentation_rect: PresentationRect,
    /// Physical backing-store/output size associated with the presentation rect.
    pub physical_output_size: UVec2,
    /// Logical viewport and projection policy.
    pub viewport: ViewportConfig,
}

/// Host scissor input for projecting logical clip rectangles into physical output space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScissorProjectionInput {
    /// Logical y-down clip rectangle resolved by the framework renderer.
    pub logical_clip: RenderClipRect,
    /// Projection fit for the frame.
    pub fit: ProjectionFit,
    /// Physical backing-store/output size for bounds clamping.
    pub physical_output_size: UVec2,
}

/// Y-down physical output scissor rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PhysicalScissorRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl PhysicalScissorRect {
    pub const fn right(self) -> i32 {
        self.x + self.width as i32
    }

    pub const fn bottom(self) -> i32 {
        self.y + self.height as i32
    }
}

/// Projects a host presentation-space pointer into logical viewport coordinates.
///
/// Returns `None` for zero-sized outputs, positions outside the presentation
/// rect, and positions that land in projection bars outside the logical scene.
pub fn project_presentation_pointer(input: PointerProjectionInput) -> Option<Vec2> {
    if input.presentation_rect.size_presentation.x <= 0.0
        || input.presentation_rect.size_presentation.y <= 0.0
        || input.physical_output_size.x == 0
        || input.physical_output_size.y == 0
    {
        return None;
    }

    let local = input.presentation_position - input.presentation_rect.origin_presentation;
    if local.x < 0.0
        || local.y < 0.0
        || local.x >= input.presentation_rect.size_presentation.x
        || local.y >= input.presentation_rect.size_presentation.y
    {
        return None;
    }

    let physical = vec2(
        local.x / input.presentation_rect.size_presentation.x * input.physical_output_size.x as f32,
        local.y / input.presentation_rect.size_presentation.y * input.physical_output_size.y as f32,
    );
    let fit = input
        .viewport
        .fit_to_physical_output(input.physical_output_size);
    if fit.is_empty() {
        return None;
    }

    let origin = fit.content_origin_physical.as_vec2();
    let content_max = origin + fit.content_size_physical.as_vec2();
    if physical.x < origin.x
        || physical.y < origin.y
        || physical.x >= content_max.x
        || physical.y >= content_max.y
    {
        return None;
    }

    Some((physical - origin) / fit.logical_to_physical_scale)
}

/// Projects a logical y-down clip rectangle into a y-down physical scissor rectangle.
///
/// The conversion rounds min edges down, max edges up, clamps to the projected
/// content rect and physical output bounds, and returns `None` for empty intersections.
pub fn project_logical_clip_to_physical_scissor(
    input: ScissorProjectionInput,
) -> Option<PhysicalScissorRect> {
    let fit = input.fit;
    if fit.is_empty() || input.physical_output_size.x == 0 || input.physical_output_size.y == 0 {
        return None;
    }

    let min = fit.content_origin_physical.as_vec2()
        + vec2(input.logical_clip.x as f32, input.logical_clip.y as f32)
            * fit.logical_to_physical_scale;
    let max = fit.content_origin_physical.as_vec2()
        + vec2(
            input.logical_clip.right() as f32,
            input.logical_clip.bottom() as f32,
        ) * fit.logical_to_physical_scale;

    let content = fit.content_rect_physical();
    let left = (min.x.floor() as i32)
        .clamp(0, input.physical_output_size.x as i32)
        .max(content.x);
    let top = (min.y.floor() as i32)
        .clamp(0, input.physical_output_size.y as i32)
        .max(content.y);
    let right = (max.x.ceil() as i32)
        .clamp(0, input.physical_output_size.x as i32)
        .min(content.right());
    let bottom = (max.y.ceil() as i32)
        .clamp(0, input.physical_output_size.y as i32)
        .min(content.bottom());

    (right > left && bottom > top).then_some(PhysicalScissorRect {
        x: left,
        y: top,
        width: (right - left) as u32,
        height: (bottom - top) as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{uvec2, vec2};

    fn viewport(projection: Projection) -> ViewportConfig {
        ViewportConfig::letterbox(uvec2(320, 240)).with_projection(projection)
    }

    #[test]
    fn constructors_and_builders_name_logical_intent() {
        assert_eq!(
            ViewportConfig::letterbox(uvec2(320, 240)),
            ViewportConfig {
                size: uvec2(320, 240),
                projection: Projection::Letterbox,
            }
        );
        assert_eq!(
            ViewportConfig::integer_scale(uvec2(320, 240)).with_size(uvec2(400, 225)),
            ViewportConfig {
                size: uvec2(400, 225),
                projection: Projection::IntegerScale,
            }
        );
        assert_eq!(
            ViewportConfig::stretch(uvec2(320, 240)).with_projection(Projection::Letterbox),
            ViewportConfig::letterbox(uvec2(320, 240))
        );
    }

    #[test]
    fn validation_rejects_zero_axes_and_host_limit_overflow() {
        assert_eq!(
            validate_logical_viewport(ViewportConfig::letterbox(uvec2(0, 240)), uvec2(640, 480)),
            Err(InvalidLogicalViewport::ZeroSize {
                width: 0,
                height: 240
            })
        );
        assert_eq!(
            validate_logical_viewport(ViewportConfig::letterbox(uvec2(800, 240)), uvec2(640, 480)),
            Err(InvalidLogicalViewport::ExceedsMaximum {
                width: 800,
                height: 240,
                max_width: 640,
                max_height: 480,
            })
        );
    }

    #[test]
    fn letterbox_centers_wide_and_tall_outputs() {
        let wide = viewport(Projection::Letterbox).fit_to_physical_output(uvec2(1000, 600));
        assert_eq!(wide.content_origin_physical, ivec2(100, 0));
        assert_eq!(wide.content_size_physical, uvec2(800, 600));
        assert_eq!(wide.logical_to_physical_scale, vec2(2.5, 2.5));

        let tall = viewport(Projection::Letterbox).fit_to_physical_output(uvec2(640, 700));
        assert_eq!(tall.content_origin_physical, ivec2(0, 110));
        assert_eq!(tall.content_size_physical, uvec2(640, 480));
        assert_eq!(tall.logical_to_physical_scale, vec2(2.0, 2.0));
    }

    #[test]
    fn output_resolution_has_no_offscreen_image() {
        let config = viewport(Projection::Letterbox);
        assert_eq!(
            config.offscreen_fit(
                RenderResolution::Output,
                FrameImage::WhenNeeded,
                uvec2(1920, 1080)
            ),
            None
        );
    }

    #[test]
    fn output_resolution_keeps_an_image_of_what_the_output_shows_when_asked() {
        let config = ViewportConfig::letterbox(uvec2(320, 240));
        let fit = config
            .offscreen_fit(
                RenderResolution::Output,
                FrameImage::Kept,
                uvec2(1920, 1080),
            )
            .unwrap();
        // The letterboxed content is 1440x1080; the bars stay on the output.
        assert_eq!(fit.physical_output_size, uvec2(1440, 1080));
        assert_eq!(fit.content_size_physical, uvec2(1440, 1080));
        assert_eq!(fit.content_origin_physical, IVec2::ZERO);
        assert_eq!(fit.logical_to_physical_scale, vec2(4.5, 4.5));
        let empty = config
            .offscreen_fit(RenderResolution::Output, FrameImage::Kept, uvec2(0, 0))
            .unwrap();
        assert_eq!(empty.physical_output_size, uvec2(1, 1));
    }

    #[test]
    fn logical_images_do_not_depend_on_the_frame_image() {
        let config = ViewportConfig::letterbox(uvec2(1280, 720));
        for resolution in [RenderResolution::Logical, RenderResolution::LogicalCapped] {
            for output in [uvec2(1920, 1080), uvec2(888, 540)] {
                assert_eq!(
                    config.offscreen_fit(resolution, FrameImage::Kept, output),
                    config.offscreen_fit(resolution, FrameImage::WhenNeeded, output)
                );
            }
        }
    }

    #[test]
    fn logical_image_keeps_the_logical_size_on_any_output() {
        let config = ViewportConfig::letterbox(uvec2(1280, 720));
        for output in [uvec2(1920, 1080), uvec2(888, 540)] {
            let fit = config
                .offscreen_fit(RenderResolution::Logical, FrameImage::WhenNeeded, output)
                .unwrap();
            assert_eq!(fit.physical_output_size, uvec2(1280, 720));
            assert_eq!(fit.logical_to_physical_scale, vec2(1.0, 1.0));
        }
    }

    #[test]
    fn capped_image_stops_at_the_logical_size_on_a_larger_output() {
        let config = ViewportConfig::letterbox(uvec2(1280, 720));
        let fit = config
            .offscreen_fit(
                RenderResolution::LogicalCapped,
                FrameImage::WhenNeeded,
                uvec2(1920, 1080),
            )
            .unwrap();
        assert_eq!(fit.physical_output_size, uvec2(1280, 720));
    }

    #[test]
    fn capped_image_is_what_a_smaller_output_shows_without_its_bars() {
        let config = ViewportConfig::letterbox(uvec2(1280, 720));
        let fit = config
            .offscreen_fit(
                RenderResolution::LogicalCapped,
                FrameImage::WhenNeeded,
                uvec2(888, 540),
            )
            .unwrap();
        assert_eq!(fit.physical_output_size, uvec2(888, 500));
        assert_eq!(fit.content_size_physical, uvec2(888, 500));
        assert_eq!(fit.content_origin_physical, IVec2::ZERO);
        assert_eq!(
            fit.logical_to_physical_scale,
            vec2(888.0 / 1280.0, 500.0 / 720.0)
        );
    }

    #[test]
    fn capped_image_is_continuous_at_the_logical_size() {
        let config = ViewportConfig::letterbox(uvec2(1280, 720));
        let size = |output| {
            config
                .offscreen_fit(
                    RenderResolution::LogicalCapped,
                    FrameImage::WhenNeeded,
                    output,
                )
                .unwrap()
                .physical_output_size
        };
        assert_eq!(size(uvec2(1279, 720)).x, 1279);
        assert_eq!(size(uvec2(1280, 720)), uvec2(1280, 720));
        assert_eq!(size(uvec2(1281, 721)), uvec2(1280, 720));
    }

    #[test]
    fn capped_image_exists_for_an_empty_output() {
        let config = ViewportConfig::letterbox(uvec2(1280, 720));
        let fit = config
            .offscreen_fit(
                RenderResolution::LogicalCapped,
                FrameImage::WhenNeeded,
                uvec2(0, 0),
            )
            .unwrap();
        assert_eq!(fit.physical_output_size, uvec2(1, 1));
    }

    #[test]
    fn stretch_uses_unequal_scale() {
        let fit = viewport(Projection::Stretch).fit_to_physical_output(uvec2(800, 600));
        assert_eq!(fit.content_origin_physical, IVec2::ZERO);
        assert_eq!(fit.content_size_physical, uvec2(800, 600));
        assert_eq!(fit.logical_to_physical_scale, vec2(2.5, 2.5));

        let unequal = viewport(Projection::Stretch).fit_to_physical_output(uvec2(800, 480));
        assert_eq!(unequal.logical_to_physical_scale, vec2(2.5, 2.0));
    }

    #[test]
    fn integer_scale_uses_floor_or_fractional_fallback() {
        let fit = viewport(Projection::IntegerScale).fit_to_physical_output(uvec2(1000, 700));
        assert_eq!(fit.content_origin_physical, ivec2(180, 110));
        assert_eq!(fit.content_size_physical, uvec2(640, 480));
        assert_eq!(fit.logical_to_physical_scale, Vec2::splat(2.0));

        let tiny = viewport(Projection::IntegerScale).fit_to_physical_output(uvec2(160, 100));
        assert_eq!(tiny.content_origin_physical, ivec2(13, 0));
        assert_eq!(tiny.content_size_physical, uvec2(133, 100));
        assert!(tiny.logical_to_physical_scale.x > 0.0);
        assert!(tiny.logical_to_physical_scale.y > 0.0);
    }

    #[test]
    fn zero_output_has_empty_fit_and_no_pointer() {
        let viewport = viewport(Projection::Letterbox);
        let fit = viewport.fit_to_physical_output(UVec2::ZERO);
        assert!(fit.is_empty());
        assert_eq!(fit.content_size_physical, UVec2::ZERO);

        let pointer = project_presentation_pointer(PointerProjectionInput {
            presentation_position: vec2(1.0, 1.0),
            presentation_rect: PresentationRect {
                origin_presentation: Vec2::ZERO,
                size_presentation: vec2(10.0, 10.0),
            },
            physical_output_size: UVec2::ZERO,
            viewport,
        });
        assert_eq!(pointer, None);
    }

    #[test]
    fn pointer_maps_content_and_rejects_bars() {
        let viewport = viewport(Projection::Letterbox);
        let rect = PresentationRect {
            origin_presentation: vec2(10.0, 20.0),
            size_presentation: vec2(1000.0, 600.0),
        };
        let center = project_presentation_pointer(PointerProjectionInput {
            presentation_position: vec2(510.0, 320.0),
            presentation_rect: rect,
            physical_output_size: uvec2(1000, 600),
            viewport,
        });
        assert_eq!(center, Some(vec2(160.0, 120.0)));

        let left_bar = project_presentation_pointer(PointerProjectionInput {
            presentation_position: vec2(50.0, 320.0),
            presentation_rect: rect,
            physical_output_size: uvec2(1000, 600),
            viewport,
        });
        assert_eq!(left_bar, None);
    }

    #[test]
    fn pointer_projection_keeps_logical_coordinates_when_physical_exceeds_presentation() {
        let viewport = viewport(Projection::Letterbox);
        let rect = PresentationRect {
            origin_presentation: vec2(10.0, 20.0),
            size_presentation: vec2(1000.0, 600.0),
        };

        let center = project_presentation_pointer(PointerProjectionInput {
            presentation_position: vec2(510.0, 320.0),
            presentation_rect: rect,
            physical_output_size: uvec2(2000, 1200),
            viewport,
        });
        assert_eq!(center, Some(vec2(160.0, 120.0)));

        let left_bar = project_presentation_pointer(PointerProjectionInput {
            presentation_position: vec2(50.0, 320.0),
            presentation_rect: rect,
            physical_output_size: uvec2(2000, 1200),
            viewport,
        });
        assert_eq!(left_bar, None);
    }

    #[test]
    fn scissor_projects_rounding_and_zero_intersections() {
        let viewport = viewport(Projection::Letterbox);
        let fit = viewport.fit_to_physical_output(uvec2(1000, 600));
        let inside = project_logical_clip_to_physical_scissor(ScissorProjectionInput {
            logical_clip: RenderClipRect {
                x: 10,
                y: 11,
                width: 20,
                height: 21,
            },
            fit,
            physical_output_size: uvec2(1000, 600),
        });
        assert_eq!(
            inside,
            Some(PhysicalScissorRect {
                x: 125,
                y: 27,
                width: 50,
                height: 53,
            })
        );

        let empty = project_logical_clip_to_physical_scissor(ScissorProjectionInput {
            logical_clip: RenderClipRect {
                x: 400,
                y: 0,
                width: 10,
                height: 10,
            },
            fit,
            physical_output_size: uvec2(1000, 600),
        });
        assert_eq!(empty, None);
    }
}
