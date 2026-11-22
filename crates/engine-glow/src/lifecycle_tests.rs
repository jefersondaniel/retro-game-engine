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
unsafe extern "system" fn delete_program(_: u32) {
    call();
    DELETIONS.with(|n| n.set(n.get() + 1));
}
/// One program per general shader variant; untinted ones compile when first
/// drawn (ADR 0082). Geometry buffers come with the first frame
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
            | "glDisable" => one_arg as *const c_void,
            "glAttachShader" => two_args as *const c_void,
            "glGetShaderiv" | "glGetProgramiv" => object_status as *const c_void,
            "glGetAttribLocation" | "glGetUniformLocation" => location as *const c_void,
            "glBindAttribLocation" => bind_location as *const c_void,
            "glUniform1i" => uniform_int as *const c_void,
            "glGenBuffers" => gen_buffers as *const c_void,
            "glDeleteBuffers" => delete_buffers as *const c_void,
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
