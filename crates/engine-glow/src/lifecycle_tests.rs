//! Driver-call recording at actual executor ownership boundaries.
//!
//! The loader exposes only GLES2 construction/deletion entry points. Missing
//! symbols panic through glow if a lifecycle path unexpectedly calls the driver.
use super::*;
use std::{cell::Cell, ffi::c_void};

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
    static DELETIONS: Cell<usize> = const { Cell::new(0) };
    static NEXT_BUFFER: Cell<u32> = const { Cell::new(1) };
    /// The error `glGetError` reports next.
    static PENDING_ERROR: Cell<u32> = const { Cell::new(glow::NO_ERROR) };
    /// Whether the driver calls every framebuffer incomplete.
    static REFUSE_FRAMEBUFFERS: Cell<bool> = const { Cell::new(false) };
}
fn call() {
    CALLS.with(|n| n.set(n.get() + 1));
}
unsafe extern "system" fn get_string(parameter: u32) -> *const u8 {
    call();
    if parameter == glow::VERSION {
        b"OpenGL ES 2.0 mock\0".as_ptr()
    } else {
        b"\0".as_ptr()
    }
}
unsafe extern "system" fn get_integer(parameter: u32, value: *mut i32) {
    call();
    unsafe {
        *value = 2048;
        if parameter == glow::MAX_VIEWPORT_DIMS {
            *value.add(1) = 2048;
        }
    }
}
unsafe extern "system" fn create_shader(_: u32) -> u32 {
    call();
    1
}
unsafe extern "system" fn create_program() -> u32 {
    call();
    1
}
unsafe extern "system" fn shader_source(_: u32, _: i32, _: *const *const i8, _: *const i32) {
    call();
}
unsafe extern "system" fn one_arg(_: u32) {
    call();
}
unsafe extern "system" fn two_args(_: u32, _: u32) {
    call();
}
unsafe extern "system" fn object_status(_: u32, _: u32, status: *mut i32) {
    call();
    unsafe {
        *status = 1;
    }
}
unsafe extern "system" fn bind_location(_: u32, _: u32, _: *const i8) {
    call();
}
unsafe extern "system" fn uniform_int(_: i32, _: i32) {
    call();
}
unsafe extern "system" fn pending_error() -> u32 {
    call();
    PENDING_ERROR.with(|error| error.replace(glow::NO_ERROR))
}
unsafe extern "system" fn location(_: u32, _: *const i8) -> i32 {
    call();
    0
}
unsafe extern "system" fn gen_buffers(count: i32, names: *mut u32) {
    call();
    for i in 0..count as usize {
        NEXT_BUFFER.with(|n| {
            unsafe {
                *names.add(i) = n.get();
            }
            n.set(n.get() + 1);
        });
    }
}
unsafe extern "system" fn delete_buffers(count: i32, _: *const u32) {
    call();
    DELETIONS.with(|n| n.set(n.get() + count as usize));
}
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn texture_image(
    _: u32,
    _: i32,
    _: i32,
    _: i32,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
    _: *const c_void,
) {
    call();
}
unsafe extern "system" fn texture_parameter(_: u32, _: u32, _: i32) {
    call();
}
unsafe extern "system" fn framebuffer_texture(_: u32, _: u32, _: u32, _: u32, _: i32) {
    call();
}
unsafe extern "system" fn framebuffer_complete(_: u32) -> u32 {
    call();
    if REFUSE_FRAMEBUFFERS.with(Cell::get) {
        glow::FRAMEBUFFER_INCOMPLETE_ATTACHMENT
    } else {
        glow::FRAMEBUFFER_COMPLETE
    }
}
unsafe extern "system" fn clear_color(_: f32, _: f32, _: f32, _: f32) {
    call();
}
unsafe extern "system" fn delete_program(_: u32) {
    call();
    DELETIONS.with(|n| n.set(n.get() + 1));
}
/// One program per general shader variant; untinted ones compile when first
/// drawn (ADR 0086). Geometry buffers come with the first frame
/// that has geometry, so a renderer that never drew owns none.
const OWNED_OBJECTS: usize = engine_gl::ShaderVariant::GENERAL_COUNT;

fn renderer() -> GlowRenderer {
    let gl = unsafe {
        glow::Context::from_loader_function(|name| match name {
            "glGetString" => get_string as *const c_void,
            "glGetIntegerv" => get_integer as *const c_void,
            "glCreateShader" => create_shader as *const c_void,
            "glCreateProgram" => create_program as *const c_void,
            "glShaderSource" => shader_source as *const c_void,
            "glCompileShader" | "glDeleteShader" | "glLinkProgram" | "glUseProgram"
            | "glDisable" | "glClear" => one_arg as *const c_void,
            "glAttachShader" | "glBindFramebuffer" | "glBindTexture" => two_args as *const c_void,
            "glTexImage2D" => texture_image as *const c_void,
            "glTexParameteri" => texture_parameter as *const c_void,
            "glFramebufferTexture2D" => framebuffer_texture as *const c_void,
            "glCheckFramebufferStatus" => framebuffer_complete as *const c_void,
            "glClearColor" => clear_color as *const c_void,
            "glGetError" => pending_error as *const c_void,
            "glGetShaderiv" | "glGetProgramiv" => object_status as *const c_void,
            "glGetAttribLocation" | "glGetUniformLocation" => location as *const c_void,
            "glBindAttribLocation" => bind_location as *const c_void,
            "glUniform1i" => uniform_int as *const c_void,
            "glGenBuffers" | "glGenTextures" | "glGenFramebuffers" => gen_buffers as *const c_void,
            "glDeleteBuffers" | "glDeleteTextures" | "glDeleteFramebuffers" => {
                delete_buffers as *const c_void
            }
            "glDeleteProgram" => delete_program as *const c_void,
            _ => std::ptr::null(),
        })
    };
    unsafe {
        GlowRenderer::new(
            gl,
            LibretroGlContext::OpenGlEs2,
            ContextOwnership::Shared,
            UVec2::splat(1024),
        )
        .unwrap()
    }
}

#[test]
fn dropping_or_abandoning_lost_context_makes_no_driver_calls() {
    let first = renderer();
    CALLS.with(|n| n.set(0));
    drop(first);
    assert_eq!(CALLS.with(Cell::get), 0);
    let second = renderer();
    CALLS.with(|n| n.set(0));
    second.abandon_after_context_loss();
    assert_eq!(CALLS.with(Cell::get), 0);
}

#[test]
fn controlled_destroy_deletes_programs_once() {
    let renderer = renderer();
    DELETIONS.with(|n| n.set(0));
    unsafe {
        renderer.delete_with_current_context();
    }
    assert_eq!(DELETIONS.with(Cell::get), OWNED_OBJECTS);
}

#[test]
fn unavailable_surface_skips_driver_even_without_frontend_framebuffer() {
    let mut executor = renderer();
    let mut builder = engine_core::host::RuntimeBuilder::new().unwrap();
    let mut renderer = builder
        .take_renderer(engine_core::RendererConfig::default())
        .unwrap();
    CALLS.with(|n| n.set(0));
    for size in [UVec2::ZERO, UVec2::new(0, 240), UVec2::new(320, 0)] {
        let stats = unsafe { executor.render(&mut renderer, size, None).unwrap() };
        assert_eq!(stats.draw_calls, 0);
        assert_eq!(CALLS.with(Cell::get), 0);
    }
    executor.abandon_after_context_loss();
}

#[test]
fn live_reset_reuses_context_and_deletes_each_object_generation_once() {
    let renderer = renderer();
    DELETIONS.with(|n| n.set(0));
    let context = unsafe { renderer.destroy_and_take_context() };
    assert_eq!(DELETIONS.with(Cell::get), OWNED_OBJECTS);
    let rebuilt = unsafe {
        GlowRenderer::new(
            context,
            LibretroGlContext::OpenGlEs2,
            ContextOwnership::Shared,
            UVec2::splat(1024),
        )
        .unwrap()
    };
    // Construction used the original dispatch table without any frontend loader.
    assert_eq!(DELETIONS.with(Cell::get), OWNED_OBJECTS);
    unsafe {
        rebuilt.delete_with_current_context();
    }
    assert_eq!(DELETIONS.with(Cell::get), 2 * OWNED_OBJECTS);
}

/// The 1280x720 viewport of a shared context, stretched to its output.
fn shared_viewport() -> ViewportConfig {
    fitted_viewport(ViewportConfig::letterbox(UVec2::new(1280, 720)), true)
}

#[test]
fn a_scene_larger_than_the_output_and_within_the_limits_gets_an_image_of_its_size() {
    let executor = renderer();
    let output = UVec2::new(480, 270);
    let image = executor
        .supersampled_image(shared_viewport(), output, UVec2::new(720, 405))
        .expect("1.5 times the output");
    assert_eq!(image.physical_output_size, UVec2::new(720, 405));
    assert_eq!(image.content_size_physical, UVec2::new(720, 405));
    assert_eq!(image.logical_to_physical_scale.x, 720.0 / 1280.0);
    // Larger on one axis is enough: the other keeps the output's size.
    assert!(executor
        .supersampled_image(shared_viewport(), output, UVec2::new(481, 270))
        .is_some());
    executor.abandon_after_context_loss();
}

#[test]
fn a_scene_that_is_not_larger_or_does_not_fit_the_context_draws_as_render_does() {
    let executor = renderer();
    let output = UVec2::new(480, 270);
    for scene in [
        // The output's own size: nothing to scale down.
        output,
        // Smaller than the output on one axis.
        UVec2::new(720, 200),
        // Beyond the 1024 the mock context allows.
        UVec2::new(1100, 620),
    ] {
        assert_eq!(
            executor.supersampled_image(shared_viewport(), output, scene),
            None,
            "{scene}"
        );
    }
    executor.abandon_after_context_loss();
}

#[test]
fn a_refused_scene_image_is_not_asked_for_again_in_that_context_only() {
    let mut executor = renderer();
    let (output, scene) = (UVec2::new(480, 270), UVec2::new(720, 405));
    executor.refuse_supersampling(scene, anyhow::anyhow!("incomplete framebuffer"), None);
    assert_eq!(
        executor.supersampled_image(shared_viewport(), output, scene),
        None
    );
    executor.abandon_after_context_loss();
    // A new context, as after a graphics reset, tries again.
    let executor = renderer();
    assert!(executor
        .supersampled_image(shared_viewport(), output, scene)
        .is_some());
    executor.abandon_after_context_loss();
}

#[test]
fn after_a_refusal_only_smaller_scenes_are_tried_each_once() {
    let mut executor = renderer();
    let output = UVec2::new(480, 270);
    let (sharp, smooth) = (UVec2::new(960, 540), UVec2::new(720, 405));
    executor.refuse_supersampling(sharp, anyhow::anyhow!("out of memory"), None);
    assert_eq!(
        executor.supersampled_image(shared_viewport(), output, sharp),
        None
    );
    assert!(
        executor
            .supersampled_image(shared_viewport(), output, smooth)
            .is_some(),
        "a smaller scene may still fit"
    );
    executor.refuse_supersampling(smooth, anyhow::anyhow!("out of memory"), None);
    for scene in [smooth, sharp, UVec2::new(721, 405)] {
        assert_eq!(
            executor.supersampled_image(shared_viewport(), output, scene),
            None,
            "{scene}"
        );
    }
    assert!(executor
        .supersampled_image(shared_viewport(), output, UVec2::new(600, 338))
        .is_some());
    executor.abandon_after_context_loss();
}

#[test]
fn a_controlled_destroy_also_deletes_the_scene_image_and_its_present_pass() {
    let mut executor = renderer();
    executor
        .begin_image(UVec2::new(720, 405), engine_core::Color::BLACK)
        .expect("the image is made");
    DELETIONS.with(|n| n.set(0));
    unsafe {
        executor.delete_with_current_context();
    }
    // The present program, its quad buffer, the framebuffer and its texture.
    const PRESENTER_OBJECTS: usize = 4;
    assert_eq!(DELETIONS.with(Cell::get), OWNED_OBJECTS + PRESENTER_OBJECTS);
}

#[test]
fn a_refused_scene_image_falls_back_and_an_error_pending_before_it_fails_the_frame() {
    let mut executor = renderer();
    let scene = UVec2::new(720, 405);
    // An error left by earlier work: the frame fails, and no size is refused.
    PENDING_ERROR.with(|error| error.set(glow::INVALID_OPERATION));
    let pending = executor.begin_scene_image(scene, engine_core::Color::BLACK, None);
    assert!(pending.is_err(), "the pending error surfaces");
    assert_eq!(executor.refused_scene, None);
    // The driver refusing the image itself: a fallback, and the size is
    // refused.
    REFUSE_FRAMEBUFFERS.with(|refuse| refuse.set(true));
    let refused = executor.begin_scene_image(scene, engine_core::Color::BLACK, None);
    REFUSE_FRAMEBUFFERS.with(|refuse| refuse.set(false));
    assert!(matches!(refused, Ok(SceneImage::Refused)));
    assert_eq!(executor.refused_scene, Some(scene));
    executor.abandon_after_context_loss();
}

#[test]
fn a_larger_refusal_after_a_smaller_one_keeps_the_smaller() {
    let mut executor = renderer();
    let output = UVec2::new(480, 270);
    let (sharp, smooth) = (UVec2::new(960, 540), UVec2::new(720, 405));
    executor.refuse_supersampling(smooth, anyhow::anyhow!("out of memory"), None);
    executor.refuse_supersampling(sharp, anyhow::anyhow!("out of memory"), None);
    assert_eq!(executor.refused_scene, Some(smooth));
    assert_eq!(
        executor.supersampled_image(shared_viewport(), output, smooth),
        None
    );
    executor.abandon_after_context_loss();
}
