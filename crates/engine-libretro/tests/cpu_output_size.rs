//! The core option "Output size" on the CPU renderer, through the exported
//! libretro entry points and a frontend whose answers are scripted (ADR
//! 0100): what is announced at load, the size and row length of the frames
//! handed over, and what a soft reset announces again.
//!
//! The CPU renderer never learns the screen, so `Auto` is the game's
//! resolution there; a longest-side cap applies as it does with OpenGL. The
//! OpenGL side, which watches the screen and grows the frontend's frame,
//! is exercised against a real EGL frontend by
//! `scripts/tests/libretro_frontend.py`.
//!
//! The exported core and its callbacks are process-wide, so the tests take
//! `SERIAL` and run one at a time.

use engine_core::{
    uvec2, vec2, Color, FrameContext, Game, GameConfig, ImageData, LayerConfig, SpriteInit,
    SpriteSource,
};
use engine_libretro::__libretro::{
    RETRO_ENVIRONMENT_GET_PREFERRED_HW_RENDER, RETRO_ENVIRONMENT_SET_HW_RENDER,
    RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS, RETRO_ENVIRONMENT_SET_PIXEL_FORMAT,
    RETRO_ENVIRONMENT_SET_SUPPORT_NO_GAME,
};
use std::{
    ffi::{c_char, c_void, CStr, CString},
    sync::{Mutex, MutexGuard},
};

// Environment calls the wrapper crate does not re-export, by their numbers
// in `libretro.h`.
const GET_SYSTEM_DIRECTORY: u32 = 9;
const GET_VARIABLE: u32 = 15;
const SET_GEOMETRY: u32 = 37;

/// `struct retro_variable`.
#[repr(C)]
struct Variable {
    key: *const c_char,
    value: *const c_char,
}

/// `struct retro_game_geometry`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Geometry {
    base_width: u32,
    base_height: u32,
    max_width: u32,
    max_height: u32,
    aspect_ratio: f32,
}

/// `struct retro_system_av_info`.
#[repr(C)]
#[derive(Default)]
struct AvInfo {
    geometry: Geometry,
    fps: f64,
    sample_rate: f64,
}

/// The game's logical size: 16:9, larger than every cap but 1024 and 1280.
const LOGICAL_WIDTH: u32 = 800;
const LOGICAL_HEIGHT: u32 = 450;
const BLUE: u32 = 0x0000_00ff;
const RED: u32 = 0x00ff_0000;

/// A blue screen with a red 400x400 square at its top left.
struct Square;

impl Game for Square {
    fn config() -> GameConfig {
        GameConfig {
            title: "Square",
            internal_resolution: uvec2(LOGICAL_WIDTH, LOGICAL_HEIGHT),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.0, 0.0, 1.0));
        let image = ctx
            .renderer
            .create_image(ImageData::rgba8(1, 1, vec![255, 0, 0, 255])?)?;
        let layer = ctx.renderer.create_layer(LayerConfig::default())?;
        ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).scale(vec2(400.0, 400.0)),
        )?;
        Ok(Self)
    }

    fn frame(&mut self, _: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

engine_libretro::export_core!(Square);

/// One frame of pixels, their top bytes dropped.
#[derive(Debug, Clone)]
struct Frame {
    pixels: Vec<u32>,
    width: u32,
    height: u32,
    pitch: usize,
}

impl Frame {
    fn at(&self, x: u32, y: u32) -> u32 {
        self.pixels[(y * self.width + x) as usize]
    }
}

#[derive(Default)]
struct Seen {
    frames: Vec<Frame>,
    geometry_changes: Vec<Geometry>,
}

static SERIAL: Mutex<()> = Mutex::new(());
/// The value of the core option "Output size"; `None` for a frontend that
/// has no core options.
static OUTPUT_SIZE: Mutex<Option<&'static CStr>> = Mutex::new(None);
static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn seen<T>(read: impl FnOnce(&mut Seen) -> T) -> T {
    read(lock(&SEEN).get_or_insert_with(Seen::default))
}

unsafe extern "C" fn environment(command: u32, data: *mut c_void) -> bool {
    match command {
        RETRO_ENVIRONMENT_GET_PREFERRED_HW_RENDER | RETRO_ENVIRONMENT_SET_HW_RENDER => false,
        GET_VARIABLE => {
            // SAFETY: libretro passes a `struct retro_variable *`.
            let variable = unsafe { &mut *data.cast::<Variable>() };
            // SAFETY: the core passes a NUL-terminated key.
            let key = unsafe { CStr::from_ptr(variable.key) };
            match (key.to_bytes(), *lock(&OUTPUT_SIZE)) {
                (b"rge_renderer", _) => {
                    variable.value = c"software".as_ptr();
                    true
                }
                (b"rge_output_size", Some(value)) => {
                    variable.value = value.as_ptr();
                    true
                }
                _ => false,
            }
        }
        SET_GEOMETRY => {
            // SAFETY: libretro passes a `struct retro_game_geometry *`.
            let geometry = unsafe { *data.cast::<Geometry>() };
            seen(|seen| seen.geometry_changes.push(geometry));
            true
        }
        GET_SYSTEM_DIRECTORY => {
            // Leaked: the frontend's string must outlive the call, and a
            // test process ends soon enough.
            let directory = Box::leak(
                CString::new(env!("CARGO_TARGET_TMPDIR"))
                    .unwrap()
                    .into_boxed_c_str(),
            );
            // SAFETY: libretro passes a `const char **`.
            unsafe { *data.cast::<*const c_char>() = directory.as_ptr() };
            true
        }
        RETRO_ENVIRONMENT_SET_PIXEL_FORMAT
        | RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS
        | RETRO_ENVIRONMENT_SET_SUPPORT_NO_GAME => true,
        _ => false,
    }
}

unsafe extern "C" fn video(data: *const c_void, width: u32, height: u32, pitch: usize) {
    assert!(!data.is_null(), "a first frame is never a duplicate");
    let mut pixels = Vec::new();
    for row in 0..height as usize {
        // SAFETY: the core hands over `height` rows `pitch` bytes apart, each
        // holding `width` aligned words.
        let words = unsafe {
            std::slice::from_raw_parts(data.byte_add(row * pitch).cast::<u32>(), width as usize)
        };
        pixels.extend(words.iter().map(|word| word & 0x00ff_ffff));
    }
    let frame = Frame {
        pixels,
        width,
        height,
        pitch,
    };
    seen(|seen| seen.frames.push(frame));
}

unsafe extern "C" fn audio(_: *const i16, frames: usize) -> usize {
    frames
}
unsafe extern "C" fn input_poll() {}
unsafe extern "C" fn input_state(_: u32, _: u32, _: u32, _: u32) -> i16 {
    0
}

/// A loaded core, unloaded when dropped. Holds the tests' lock.
struct Loaded {
    _serial: MutexGuard<'static, ()>,
}

/// Load the core without content, with the option "Output size" at
/// `output_size`, and give back what it announces.
fn load(output_size: Option<&'static CStr>) -> (Loaded, Geometry) {
    let serial = lock(&SERIAL);
    *lock(&OUTPUT_SIZE) = output_size;
    *lock(&SEEN) = None;
    retro_set_environment(Some(environment));
    retro_set_video_refresh(Some(video));
    retro_set_audio_sample_batch(Some(audio));
    retro_set_input_poll(Some(input_poll));
    retro_set_input_state(Some(input_state));
    retro_init();
    assert!(retro_load_game(std::ptr::null()), "the CPU load fails");
    // A frontend asks once the load returns.
    let mut info = AvInfo::default();
    retro_get_system_av_info(std::ptr::from_mut(&mut info).cast());
    (Loaded { _serial: serial }, info.geometry)
}

impl Drop for Loaded {
    fn drop(&mut self) {
        retro_unload_game();
        retro_deinit();
    }
}

fn last_frame() -> Frame {
    retro_run();
    seen(|seen| seen.frames.last().cloned()).expect("a frame was handed over")
}

fn whole(width: u32, height: u32) -> Geometry {
    Geometry {
        base_width: width,
        base_height: height,
        max_width: width,
        max_height: height,
        aspect_ratio: LOGICAL_WIDTH as f32 / LOGICAL_HEIGHT as f32,
    }
}

#[test]
fn a_cap_draws_and_announces_the_capped_size() {
    let (_core, announced) = load(Some(c"384"));
    // 450 * 384 / 800 = 216; the shape the frontend shows is the game's.
    assert_eq!(announced, whole(384, 216));
    let frame = last_frame();
    assert_eq!((frame.width, frame.height), (384, 216));
    assert_eq!(frame.pitch, 384 * 4);
    // The square is 400 of 800 across and 400 of 450 down: 192 by 192.
    assert_eq!(frame.at(10, 10), RED);
    assert_eq!(frame.at(190, 190), RED);
    assert_eq!(frame.at(194, 10), BLUE);
    assert_eq!(frame.at(10, 194), BLUE);
    assert_eq!(frame.at(383, 215), BLUE);
    // Nothing changed, so nothing is announced.
    seen(|seen| assert!(seen.geometry_changes.is_empty()));
}

#[test]
fn auto_on_the_cpu_is_the_game_resolution() {
    for output_size in [None, Some(c"auto"), Some(c"full")] {
        let (_core, announced) = load(output_size);
        assert_eq!(announced, whole(LOGICAL_WIDTH, LOGICAL_HEIGHT));
        let frame = last_frame();
        assert_eq!((frame.width, frame.height), (LOGICAL_WIDTH, LOGICAL_HEIGHT));
        assert_eq!(frame.pitch, LOGICAL_WIDTH as usize * 4);
        assert_eq!(frame.at(399, 399), RED);
        assert_eq!(frame.at(401, 10), BLUE);
    }
}

#[test]
fn a_cap_larger_than_the_game_is_the_game_resolution() {
    let (_core, announced) = load(Some(c"1024"));
    assert_eq!(announced, whole(LOGICAL_WIDTH, LOGICAL_HEIGHT));
    let frame = last_frame();
    assert_eq!((frame.width, frame.height), (LOGICAL_WIDTH, LOGICAL_HEIGHT));
}

#[test]
fn a_soft_reset_announces_the_capped_size_again() {
    let (_core, _) = load(Some(c"512"));
    last_frame();
    retro_reset();
    let frame = last_frame();
    assert_eq!((frame.width, frame.height), (512, 288));
    assert_eq!(frame.at(10, 10), RED);
    seen(|seen| assert_eq!(seen.geometry_changes, [whole(512, 288)]));
}
