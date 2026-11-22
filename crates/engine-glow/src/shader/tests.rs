//! Which programs compile when: the general ones at startup, an untinted one
//! when first drawn, and its general twin when the driver refuses it. The
//! driver is a table of stubs that count programs, can refuse links, and can
//! queue GL errors with a refusal.

use std::cell::Cell;
use std::ffi::c_void;

use super::*;

thread_local! {
    static PROGRAMS_CREATED: Cell<u32> = const { Cell::new(0) };
    static CURRENT_PROGRAM: Cell<u32> = const { Cell::new(0) };
    static REFUSE_LINKS: Cell<bool> = const { Cell::new(false) };
    /// Errors a refused link queues, and whether the error queue never
    /// empties, as on a lost context.
    static ERRORS_PER_REFUSAL: Cell<u32> = const { Cell::new(0) };
    static ERRORS_FOREVER: Cell<bool> = const { Cell::new(false) };
    static QUEUED_ERRORS: Cell<u32> = const { Cell::new(0) };
    static ERROR_READS: Cell<u32> = const { Cell::new(0) };
}

unsafe extern "system" fn get_string(_: u32) -> *const u8 {
    c"OpenGL ES 2.0 stub".as_ptr().cast()
}
unsafe extern "system" fn get_integer(_: u32, value: *mut i32) {
    unsafe { *value = 0 };
}
unsafe extern "system" fn create_object(_: u32) -> u32 {
    1
}
unsafe extern "system" fn create_program() -> u32 {
    PROGRAMS_CREATED.with(|count| {
        count.set(count.get() + 1);
        count.get()
    })
}
unsafe extern "system" fn use_program(program: u32) {
    CURRENT_PROGRAM.with(|current| current.set(program));
}
unsafe extern "system" fn shader_source(_: u32, _: i32, _: *const *const i8, _: *const i32) {}
unsafe extern "system" fn one_argument(_: u32) {}
unsafe extern "system" fn two_arguments(_: u32, _: u32) {}
unsafe extern "system" fn shader_status(_: u32, _: u32, status: *mut i32) {
    unsafe { *status = 1 };
}
unsafe extern "system" fn program_status(_: u32, parameter: u32, status: *mut i32) {
    let value = match parameter {
        glow::LINK_STATUS if REFUSE_LINKS.with(Cell::get) => {
            QUEUED_ERRORS
                .with(|queued| queued.set(queued.get() + ERRORS_PER_REFUSAL.with(Cell::get)));
            0
        }
        glow::LINK_STATUS => 1,
        // No log.
        _ => 0,
    };
    unsafe { *status = value };
}
unsafe extern "system" fn get_error() -> u32 {
    ERROR_READS.with(|reads| reads.set(reads.get() + 1));
    if ERRORS_FOREVER.with(Cell::get) {
        return glow::CONTEXT_LOST;
    }
    QUEUED_ERRORS.with(|queued| match queued.get() {
        0 => glow::NO_ERROR,
        count => {
            queued.set(count - 1);
            glow::OUT_OF_MEMORY
        }
    })
}
unsafe extern "system" fn bind_location(_: u32, _: u32, _: *const i8) {}
unsafe extern "system" fn uniform_location(_: u32, _: *const i8) -> i32 {
    0
}
unsafe extern "system" fn uniform_1i(_: i32, _: i32) {}
unsafe extern "system" fn uniform_2f(_: i32, _: f32, _: f32) {}
unsafe extern "system" fn uniform_3f(_: i32, _: f32, _: f32, _: f32) {}
unsafe extern "system" fn uniform_4f(_: i32, _: f32, _: f32, _: f32, _: f32) {}

/// A fresh stub driver. The counters are reset here, so tests don't depend
/// on running on threads of their own.
fn stub_gl() -> glow::Context {
    PROGRAMS_CREATED.with(|count| count.set(0));
    CURRENT_PROGRAM.with(|current| current.set(0));
    REFUSE_LINKS.with(|refuse| refuse.set(false));
    ERRORS_PER_REFUSAL.with(|errors| errors.set(0));
    ERRORS_FOREVER.with(|forever| forever.set(false));
    QUEUED_ERRORS.with(|queued| queued.set(0));
    ERROR_READS.with(|reads| reads.set(0));
    unsafe {
        glow::Context::from_loader_function(|name| match name {
            "glGetString" => get_string as *const c_void,
            "glGetIntegerv" => get_integer as *const c_void,
            "glCreateShader" => create_object as *const c_void,
            "glCreateProgram" => create_program as *const c_void,
            "glUseProgram" => use_program as *const c_void,
            "glShaderSource" => shader_source as *const c_void,
            "glCompileShader" | "glDeleteShader" | "glLinkProgram" | "glDeleteProgram" => {
                one_argument as *const c_void
            }
            "glAttachShader" => two_arguments as *const c_void,
            "glGetShaderiv" => shader_status as *const c_void,
            "glGetProgramiv" => program_status as *const c_void,
            "glBindAttribLocation" => bind_location as *const c_void,
            "glGetUniformLocation" => uniform_location as *const c_void,
            "glUniform1i" => uniform_1i as *const c_void,
            "glUniform2f" => uniform_2f as *const c_void,
            "glUniform3f" => uniform_3f as *const c_void,
            "glUniform4f" => uniform_4f as *const c_void,
            "glGetError" => get_error as *const c_void,
            _ => std::ptr::null(),
        })
    }
}

fn programs_created() -> u32 {
    PROGRAMS_CREATED.with(Cell::get)
}

fn current_program() -> u32 {
    CURRENT_PROGRAM.with(Cell::get)
}

#[test]
fn startup_compiles_the_general_programs_and_an_untinted_one_compiles_when_first_drawn() {
    let gl = stub_gl();
    let mut programs = ShaderPrograms::new(&gl, ShaderDialect::GlslEs100).expect("programs");
    assert_eq!(programs_created(), ShaderVariant::GENERAL_COUNT as u32);

    let untinted = ShaderVariant::default().with_untinted(true);
    assert!(programs.use_variant(&gl, untinted));
    assert_eq!(programs_created(), ShaderVariant::GENERAL_COUNT as u32 + 1);
    let untinted_program = current_program();

    assert!(programs.use_variant(&gl, ShaderVariant::default()));
    assert!(programs.use_variant(&gl, untinted));
    assert_eq!(current_program(), untinted_program);
    assert_eq!(
        programs_created(),
        ShaderVariant::GENERAL_COUNT as u32 + 1,
        "compiled once"
    );
    // An untinted program takes neither a source scale nor a layer color.
    assert!(!programs.set_source_scale(&gl, SourceScale::ONE));
    assert!(!programs.set_layer_color(&gl, LayerColor::opacity(0.5)));
}

#[test]
fn an_untinted_program_the_driver_refuses_draws_as_its_general_twin() {
    let gl = stub_gl();
    let mut programs = ShaderPrograms::new(&gl, ShaderDialect::GlslEs100).expect("programs");
    let general = ShaderVariant::new(true, false).with_palette(true);
    programs.use_variant(&gl, general);
    let general_program = current_program();
    programs.use_variant(&gl, ShaderVariant::default());

    REFUSE_LINKS.with(|refuse| refuse.set(true));
    assert!(programs.use_variant(&gl, general.with_untinted(true)));
    assert_eq!(current_program(), general_program);
    let attempts = programs_created();

    // Refused once, never compiled again.
    programs.use_variant(&gl, ShaderVariant::default());
    assert!(programs.use_variant(&gl, general.with_untinted(true)));
    assert_eq!(current_program(), general_program);
    assert_eq!(programs_created(), attempts);
    REFUSE_LINKS.with(|refuse| refuse.set(false));
}

#[test]
fn errors_a_refusal_leaves_do_not_fail_the_next_upload() {
    let gl = stub_gl();
    let mut programs = ShaderPrograms::new(&gl, ShaderDialect::GlslEs100).expect("programs");
    REFUSE_LINKS.with(|refuse| refuse.set(true));
    ERRORS_PER_REFUSAL.with(|errors| errors.set(2));
    programs.use_variant(&gl, ShaderVariant::default().with_untinted(true));
    // What a texture upload checks right after its own calls.
    let upload = crate::upload::check_error(unsafe { gl.get_error() }, "texture upload");
    assert!(upload.is_ok(), "{upload:?}");
}

#[test]
fn a_refusal_on_a_lost_context_reads_a_bounded_number_of_errors() {
    let gl = stub_gl();
    let mut programs = ShaderPrograms::new(&gl, ShaderDialect::GlslEs100).expect("programs");
    REFUSE_LINKS.with(|refuse| refuse.set(true));
    ERRORS_FOREVER.with(|forever| forever.set(true));
    programs.use_variant(&gl, ShaderVariant::default().with_untinted(true));
    let reads = ERROR_READS.with(Cell::get) as usize;
    assert!((1..=MOST_ERRORS_DRAINED).contains(&reads), "{reads} reads");
}
