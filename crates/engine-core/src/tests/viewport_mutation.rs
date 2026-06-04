//! Renderer logical viewport mutation and validation checks.

use super::*;

#[test]
fn renderer_exposes_and_updates_logical_viewport() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    assert_eq!(renderer.viewport(), ViewportConfig::default());
    assert_eq!(renderer.max_logical_viewport_size(), uvec2(16_384, 16_384));

    let viewport = ViewportConfig::integer_scale(uvec2(320, 240));
    renderer.set_logical_viewport(viewport)?;

    assert_eq!(renderer.viewport(), viewport);
    Ok(())
}

#[test]
fn renderer_rejects_invalid_construction_viewport() {
    let error = Renderer::new(RendererConfig {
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
    let mut renderer = Renderer::new(RendererConfig {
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
    let mut renderer = Renderer::new(RendererConfig::default())?;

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
    let mut renderer = Renderer::new(RendererConfig::default())?;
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
