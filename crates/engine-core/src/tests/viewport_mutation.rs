//! Renderer logical viewport mutation and validation checks.

use super::*;

#[test]
fn renderer_exposes_and_updates_logical_viewport() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    assert_eq!(renderer.viewport(), ViewportConfig::default());
    assert_eq!(renderer.max_logical_viewport_size(), uvec2(16_384, 16_384));

    let viewport = ViewportConfig::integer_scale(uvec2(320, 240));
    renderer.set_logical_viewport(viewport)?;

    assert_eq!(renderer.viewport(), viewport);
    Ok(())
}

#[test]
fn renderer_rejects_invalid_construction_viewport() {
    let error = test_renderer(RendererConfig {
        viewport: ViewportConfig::letterbox(uvec2(0, 240)),
        ..RendererConfig::default()
    })
    .expect_err("zero logical viewport should be rejected");

    assert!(matches!(
        error.downcast_ref::<InvalidLogicalViewport>(),
        Some(InvalidLogicalViewport::ZeroSize {
            width: 0,
            height: 240
        })
    ));
}

#[test]
fn runtime_validation_preserves_previous_viewport_on_error() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig {
        backend_caps: RendererBackendCaps {
            max_logical_viewport_size: uvec2(640, 480),
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    })?;
    let initial = renderer.viewport();

    let error = renderer
        .set_logical_viewport(ViewportConfig::stretch(uvec2(800, 480)))
        .expect_err("over-limit viewport should be rejected");

    assert!(matches!(
        error.downcast_ref::<InvalidLogicalViewport>(),
        Some(InvalidLogicalViewport::ExceedsMaximum {
            width: 800,
            height: 480,
            max_width: 640,
            max_height: 480,
        })
    ));
    assert_eq!(renderer.viewport(), initial);
    Ok(())
}

#[test]
fn projection_only_and_size_only_changes_are_valid() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;

    renderer.set_logical_viewport(renderer.viewport().with_projection(Projection::Stretch))?;
    assert_eq!(renderer.viewport().projection, Projection::Stretch);
    assert_eq!(renderer.viewport().size, ViewportConfig::default().size);

    renderer.set_logical_viewport(renderer.viewport().with_size(uvec2(426, 240)))?;
    assert_eq!(renderer.viewport().projection, Projection::Stretch);
    assert_eq!(renderer.viewport().size, uvec2(426, 240));
    Ok(())
}

#[test]
fn reset_caps_reject_current_viewport_over_new_limit() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    renderer.set_logical_viewport(ViewportConfig::letterbox(uvec2(800, 600)))?;

    let error = crate::host::refresh_renderer_backend_caps_for_reset(
        &mut renderer,
        RendererBackendCaps {
            max_logical_viewport_size: uvec2(640, 480),
            ..RendererBackendCaps::default()
        },
    )
    .expect_err("reset caps should preserve logical viewport invariant");

    assert!(matches!(
        error.downcast_ref::<InvalidLogicalViewport>(),
        Some(InvalidLogicalViewport::ExceedsMaximum {
            width: 800,
            height: 600,
            max_width: 640,
            max_height: 480,
        })
    ));
    assert_eq!(renderer.max_logical_viewport_size(), uvec2(16_384, 16_384));
    Ok(())
}

#[test]
fn a_frame_image_is_kept_while_frames_are_not_cleared_or_when_asked() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    assert_eq!(renderer.clear_mode(), ClearMode::Always);
    assert_eq!(renderer.required_frame_image(), FrameImage::WhenNeeded);
    renderer.set_clear_mode(ClearMode::Never);
    assert_eq!(renderer.required_frame_image(), FrameImage::Kept);
    renderer.set_clear_mode(ClearMode::Always);
    renderer.set_frame_image(FrameImage::Kept);
    assert_eq!(renderer.required_frame_image(), FrameImage::Kept);
    Ok(())
}

#[test]
fn a_repeat_request_holds_for_one_render() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    assert!(!host::take_repeat_request(&mut renderer));
    renderer.repeat_frame();
    assert!(host::take_repeat_request(&mut renderer));
    assert!(!host::take_repeat_request(&mut renderer), "taken once");
    Ok(())
}

#[test]
fn a_present_color_keeps_an_image_while_it_changes_anything() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    assert!(renderer.present_color().is_identity());
    let halved = PresentColor::tint(Color::rgb(0.5, 0.5, 0.5));
    renderer.set_present_color(halved);
    assert_eq!(renderer.present_color(), halved);
    assert_eq!(renderer.required_frame_image(), FrameImage::Kept);
    renderer.set_present_color(PresentColor::tint(Color::WHITE).add(Color::rgb(0.1, 0.0, 0.0)));
    assert_eq!(
        renderer.required_frame_image(),
        FrameImage::Kept,
        "an add alone"
    );
    renderer.set_present_color(PresentColor::identity());
    assert_eq!(renderer.required_frame_image(), FrameImage::WhenNeeded);
    Ok(())
}
