//! Driver calls of the present pass, counted through a recording loader.
//!
//! The loader resolves only what the presenter calls; a missing symbol
//! panics through glow, so an unexpected call fails the test.
use super::present::{ImageFailure, LogicalPresenter};
use engine_core::{
    uvec2, Color, PresentColor, PresentFilter, Projection, ProjectionFit, UVec2, ViewportConfig,
};
use engine_gl::ShaderDialect;
use std::{cell::Cell, ffi::c_void};

thread_local! {
    static DRAWS: Cell<u32> = const { Cell::new(0) };
    static BUFFER_UPLOADS: Cell<u32> = const { Cell::new(0) };
    static BUFFER_UPLOAD_BYTES: Cell<isize> = const { Cell::new(0) };
    static NEXT_NAME: Cell<u32> = const { Cell::new(1) };
    /// Whether the driver refuses every framebuffer as incomplete.
    static REFUSE_FRAMEBUFFERS: Cell<bool> = const { Cell::new(false) };
    /// Whether allocating texture storage runs out of memory, while
    /// framebuffers are still called complete.
    static OUT_OF_MEMORY: Cell<bool> = const { Cell::new(false) };
    /// The error `glGetError` reports next.
    static PENDING_ERROR: Cell<u32> = const { Cell::new(glow::NO_ERROR) };
    static TEXTURE_DELETIONS: Cell<i32> = const { Cell::new(0) };
}

fn reset_counts() {
    DRAWS.with(|n| n.set(0));
    BUFFER_UPLOADS.with(|n| n.set(0));
    BUFFER_UPLOAD_BYTES.with(|n| n.set(0));
}

fn counts() -> (u32, u32, isize) {
    (
        DRAWS.with(Cell::get),
        BUFFER_UPLOADS.with(Cell::get),
        BUFFER_UPLOAD_BYTES.with(Cell::get),
    )
}

unsafe extern "system" fn ignore_one(_: u32) {}
unsafe extern "system" fn ignore_two(_: u32, _: u32) {}
unsafe extern "system" fn ignore_texture_parameter(_: u32, _: u32, _: i32) {}
unsafe extern "system" fn ignore_four_ints(_: i32, _: i32, _: i32, _: i32) {}
unsafe extern "system" fn ignore_four_floats(_: f32, _: f32, _: f32, _: f32) {}
unsafe extern "system" fn ignore_uniform_int(_: i32, _: i32) {}
unsafe extern "system" fn ignore_uniform_three(_: i32, _: f32, _: f32, _: f32) {}
unsafe extern "system" fn ignore_shader_source(_: u32, _: i32, _: *const *const i8, _: *const i32) {
}
unsafe extern "system" fn ignore_bind_location(_: u32, _: u32, _: *const i8) {}
unsafe extern "system" fn ignore_delete(_: i32, _: *const u32) {}
unsafe extern "system" fn ignore_framebuffer_texture(_: u32, _: u32, _: u32, _: u32, _: i32) {}
unsafe extern "system" fn ignore_attribute_pointer(
    _: u32,
    _: i32,
    _: u32,
    _: u8,
    _: i32,
    _: *const c_void,
) {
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
    if OUT_OF_MEMORY.with(Cell::get) {
        PENDING_ERROR.with(|error| error.set(glow::OUT_OF_MEMORY));
    }
}
unsafe extern "system" fn get_error() -> u32 {
    PENDING_ERROR.with(|error| error.replace(glow::NO_ERROR))
}
unsafe extern "system" fn delete_textures(count: i32, _: *const u32) {
    TEXTURE_DELETIONS.with(|n| n.set(n.get() + count));
}
unsafe extern "system" fn get_string(parameter: u32) -> *const u8 {
    if parameter == glow::VERSION {
        c"OpenGL ES 2.0 mock".as_ptr().cast()
    } else {
        c"".as_ptr().cast()
    }
}
unsafe extern "system" fn get_integer(_: u32, value: *mut i32) {
    unsafe { *value = 0 };
}
unsafe extern "system" fn new_name() -> u32 {
    NEXT_NAME.with(|n| {
        let name = n.get();
        n.set(name + 1);
        name
    })
}
unsafe extern "system" fn new_shader(_: u32) -> u32 {
    unsafe { new_name() }
}
unsafe extern "system" fn new_names(count: i32, names: *mut u32) {
    for index in 0..count as usize {
        unsafe { *names.add(index) = new_name() };
    }
}
unsafe extern "system" fn status_ok(_: u32, _: u32, status: *mut i32) {
    unsafe { *status = 1 };
}
unsafe extern "system" fn uniform_location(_: u32, _: *const i8) -> i32 {
    0
}
unsafe extern "system" fn framebuffer_complete(_: u32) -> u32 {
    if REFUSE_FRAMEBUFFERS.with(Cell::get) {
        glow::FRAMEBUFFER_INCOMPLETE_ATTACHMENT
    } else {
        glow::FRAMEBUFFER_COMPLETE
    }
}
unsafe extern "system" fn buffer_data(_: u32, size: isize, _: *const c_void, _: u32) {
    BUFFER_UPLOADS.with(|n| n.set(n.get() + 1));
    BUFFER_UPLOAD_BYTES.with(|n| n.set(n.get() + size));
}
unsafe extern "system" fn draw_arrays(_: u32, _: i32, _: i32) {
    DRAWS.with(|n| n.set(n.get() + 1));
}

fn context() -> glow::Context {
    unsafe {
        glow::Context::from_loader_function(|name| match name {
            "glGetString" => get_string as *const c_void,
            "glGetIntegerv" => get_integer as *const c_void,
            "glCreateShader" => new_shader as *const c_void,
            "glCreateProgram" => new_name as *const c_void,
            "glGenBuffers" | "glGenTextures" | "glGenFramebuffers" => new_names as *const c_void,
            "glShaderSource" => ignore_shader_source as *const c_void,
            "glCompileShader"
            | "glDeleteShader"
            | "glLinkProgram"
            | "glUseProgram"
            | "glDisable"
            | "glClear"
            | "glActiveTexture"
            | "glDeleteProgram"
            | "glEnableVertexAttribArray"
            | "glDisableVertexAttribArray" => ignore_one as *const c_void,
            "glAttachShader" | "glBindTexture" | "glBindBuffer" | "glBindFramebuffer" => {
                ignore_two as *const c_void
            }
            "glGetShaderiv" | "glGetProgramiv" => status_ok as *const c_void,
            "glGetUniformLocation" => uniform_location as *const c_void,
            "glBindAttribLocation" => ignore_bind_location as *const c_void,
            "glTexImage2D" => texture_image as *const c_void,
            "glGetError" => get_error as *const c_void,
            "glTexParameteri" => ignore_texture_parameter as *const c_void,
            "glFramebufferTexture2D" => ignore_framebuffer_texture as *const c_void,
            "glCheckFramebufferStatus" => framebuffer_complete as *const c_void,
            "glDeleteTextures" => delete_textures as *const c_void,
            "glDeleteFramebuffers" | "glDeleteBuffers" => ignore_delete as *const c_void,
            "glViewport" => ignore_four_ints as *const c_void,
            "glClearColor" => ignore_four_floats as *const c_void,
            "glUniform1i" => ignore_uniform_int as *const c_void,
            "glUniform3f" => ignore_uniform_three as *const c_void,
            "glVertexAttribPointer" => ignore_attribute_pointer as *const c_void,
            "glBufferData" => buffer_data as *const c_void,
            "glDrawArrays" => draw_arrays as *const c_void,
            _ => std::ptr::null(),
        })
    }
}

fn fit(projection: Projection, output: UVec2) -> ProjectionFit {
    ViewportConfig {
        size: uvec2(320, 240),
        projection,
    }
    .fit_to_physical_output(output)
}

fn present(
    presenter: &mut LogicalPresenter,
    gl: &glow::Context,
    fit: ProjectionFit,
    filter: PresentFilter,
) -> engine_gl::PresentPass {
    presenter.present(
        gl,
        None,
        fit,
        [0.0; 4],
        filter,
        PresentColor::identity(),
        false,
    )
}

#[test]
fn the_quad_is_uploaded_once_and_drawn_every_frame_until_the_fit_changes() {
    let gl = context();
    let mut presenter = LogicalPresenter::new(&gl, ShaderDialect::GlslEs100).unwrap();
    presenter.begin(&gl, uvec2(320, 240), Color::BLACK).unwrap();
    let letterboxed = fit(Projection::IntegerScale, uvec2(1280, 800));
    reset_counts();
    let first = present(&mut presenter, &gl, letterboxed, PresentFilter::Nearest);
    assert_eq!(
        counts(),
        (1, 1, 64),
        "the first present sends the 64-byte quad"
    );
    assert_eq!(
        (
            first.draw_calls,
            first.buffer_uploads,
            first.buffer_upload_bytes
        ),
        (1, 1, 64)
    );
    reset_counts();
    for filter in [
        PresentFilter::Nearest,
        PresentFilter::Linear,
        PresentFilter::Nearest,
    ] {
        let pass = present(&mut presenter, &gl, letterboxed, filter);
        assert_eq!((pass.draw_calls, pass.buffer_uploads), (1, 0));
    }
    assert_eq!(
        counts(),
        (3, 0, 0),
        "an unchanged fit draws without sending, whatever the filter"
    );
    reset_counts();
    let resized = fit(Projection::IntegerScale, uvec2(1920, 1080));
    present(&mut presenter, &gl, resized, PresentFilter::Nearest);
    present(&mut presenter, &gl, resized, PresentFilter::Nearest);
    let moved = fit(Projection::Stretch, uvec2(1920, 1080));
    present(&mut presenter, &gl, moved, PresentFilter::Nearest);
    assert_eq!(
        counts(),
        (3, 2, 128),
        "a resize and a moved fit send it once each"
    );
    presenter.delete_with_current_context(&gl);
}

#[test]
fn a_new_presenter_sends_the_quad_again() {
    let gl = context();
    let letterboxed = fit(Projection::IntegerScale, uvec2(1280, 800));
    for _ in 0..2 {
        // A graphics reset deletes the presenter and makes a new one.
        let mut presenter = LogicalPresenter::new(&gl, ShaderDialect::GlslEs100).unwrap();
        presenter.begin(&gl, uvec2(320, 240), Color::BLACK).unwrap();
        reset_counts();
        present(&mut presenter, &gl, letterboxed, PresentFilter::Nearest);
        present(&mut presenter, &gl, letterboxed, PresentFilter::Nearest);
        assert_eq!(counts(), (2, 1, 64));
        presenter.delete_with_current_context(&gl);
    }
}

#[test]
fn without_an_image_nothing_is_presented_or_counted() {
    let gl = context();
    let mut presenter = LogicalPresenter::new(&gl, ShaderDialect::GlslEs100).unwrap();
    reset_counts();
    let pass = present(
        &mut presenter,
        &gl,
        fit(Projection::IntegerScale, uvec2(1280, 800)),
        PresentFilter::Nearest,
    );
    assert_eq!(pass, engine_gl::PresentPass::default());
    assert_eq!(counts(), (0, 0, 0));
    presenter.delete_with_current_context(&gl);
}

#[test]
fn an_image_the_driver_refuses_is_an_error_that_leaves_no_image_behind() {
    let gl = context();
    let mut presenter = LogicalPresenter::new(&gl, ShaderDialect::GlslEs100).unwrap();
    presenter.begin(&gl, uvec2(320, 240), Color::BLACK).unwrap();
    // A larger image, as a scene drawn larger than the output asks for.
    REFUSE_FRAMEBUFFERS.with(|refuse| refuse.set(true));
    let refused = presenter.begin(&gl, uvec2(640, 480), Color::BLACK);
    REFUSE_FRAMEBUFFERS.with(|refuse| refuse.set(false));
    assert!(refused.is_err(), "an incomplete framebuffer is an error");
    reset_counts();
    let pass = present(
        &mut presenter,
        &gl,
        fit(Projection::Stretch, uvec2(320, 240)),
        PresentFilter::Linear,
    );
    assert_eq!(
        pass.draw_calls, 0,
        "the old image went, the new one never came"
    );
    // The output-sized image a host falls back to can still be made, and
    // starts from the clear color.
    assert!(!presenter.begin(&gl, uvec2(320, 240), Color::BLACK).unwrap());
    presenter.delete_with_current_context(&gl);
}

#[test]
fn storage_the_driver_runs_out_of_memory_for_is_a_refusal_even_with_a_complete_framebuffer() {
    let gl = context();
    let mut presenter = LogicalPresenter::new(&gl, ShaderDialect::GlslEs100).unwrap();
    presenter.begin(&gl, uvec2(320, 240), Color::BLACK).unwrap();
    TEXTURE_DELETIONS.with(|n| n.set(0));
    OUT_OF_MEMORY.with(|refuse| refuse.set(true));
    let refused = presenter.begin(&gl, uvec2(640, 480), Color::BLACK);
    OUT_OF_MEMORY.with(|refuse| refuse.set(false));
    let error = refused.expect_err("out of memory is an error");
    assert!(format!("{error:#}").contains("0x0505"), "{error:#}");
    assert_eq!(
        TEXTURE_DELETIONS.with(Cell::get),
        2,
        "the old image's texture and the one that got no storage"
    );
    assert_eq!(
        PENDING_ERROR.with(Cell::get),
        glow::NO_ERROR,
        "the error was read, not left for the next upload"
    );
    reset_counts();
    let pass = present(
        &mut presenter,
        &gl,
        fit(Projection::Stretch, uvec2(320, 240)),
        PresentFilter::Linear,
    );
    assert_eq!(pass.draw_calls, 0, "nothing is drawn through the image");
    assert!(!presenter.begin(&gl, uvec2(320, 240), Color::BLACK).unwrap());
    presenter.delete_with_current_context(&gl);
}

#[test]
fn an_error_pending_before_the_image_is_not_the_images_and_refuses_nothing() {
    let gl = context();
    let mut presenter = LogicalPresenter::new(&gl, ShaderDialect::GlslEs100).unwrap();
    // Left by earlier work, the frontend's or this renderer's.
    PENDING_ERROR.with(|error| error.set(glow::INVALID_OPERATION));
    match presenter.begin(&gl, uvec2(640, 480), Color::BLACK) {
        Err(ImageFailure::ErrorAlreadyPending(error)) => {
            assert!(format!("{error:#}").contains("0x0502"), "{error:#}")
        }
        Err(ImageFailure::Refused(error)) => panic!("taken as a refusal: {error:#}"),
        Ok(_) => panic!("a pending error went unnoticed"),
    }
    // With nothing pending, the same image is made.
    assert!(!presenter.begin(&gl, uvec2(640, 480), Color::BLACK).unwrap());
    presenter.delete_with_current_context(&gl);
}
