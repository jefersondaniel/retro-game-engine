//! The core option "Output size" on the CPU renderer, through the exported
//! libretro entry points and a frontend whose answers are scripted (ADR
//! 0100): what is announced at load, the size and row length of the frames
//! handed over, what a soft reset announces again, a game changing its
//! logical size, kept frames under a present colour, and a frontend that
//! refuses `SET_GEOMETRY`; and that the option "Output quality" changes
//! nothing on the CPU (ADR 0101).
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
    uvec2, vec2, ActionBinding, ClearMode, Color, FrameContext, Game, GameConfig, ImageData,
    InputConfig, LayerConfig, PlayerButton, PlayerId, PresentColor, SpriteInit, SpriteSource,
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
const SHUTDOWN: u32 = 7;
const GET_SYSTEM_DIRECTORY: u32 = 9;
const GET_VARIABLE: u32 = 15;
const SET_SYSTEM_AV_INFO: u32 = 32;
const SET_GEOMETRY: u32 = 37;
/// `RETRO_DEVICE_JOYPAD`, and the RetroPad buttons the tests press.
const JOYPAD: u32 = 1;
const RETROPAD_B: u32 = 0;
const RETROPAD_SELECT: u32 = 2;
const RETROPAD_START: u32 = 3;
const RETROPAD_A: u32 = 8;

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
#[derive(Debug, Clone, Copy, Default)]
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
const GREEN: u32 = 0x0000_ff00;
/// Red and blue through a present colour of one half.
const DIM_RED: u32 = 0x0080_0000;
const DIM_BLUE: u32 = 0x0000_0080;
/// The logical sizes the game switches to: one whose capped frame rounds a
/// side (1000x700 within 512 is 512x358.4), and one smaller than the game.
const ROUNDED: engine_core::UVec2 = uvec2(1000, 700);
const SMALLER: engine_core::UVec2 = uvec2(400, 225);

const GROW: &str = "grow";
const SHRINK: &str = "shrink";
const KEEP: &str = "keep";
const DIM: &str = "dim";
const ACTIONS: &[ActionBinding] = &[
    ActionBinding::player(GROW, PlayerId::P1, PlayerButton::Select),
    ActionBinding::player(SHRINK, PlayerId::P1, PlayerButton::Start),
    // RetroPad B and A are the engine's South and East buttons, A and B.
    ActionBinding::player(KEEP, PlayerId::P1, PlayerButton::A),
    ActionBinding::player(DIM, PlayerId::P1, PlayerButton::B),
];

/// A blue screen with a red 400x400 square at its top left, and a green
/// 100x100 square at 900,600, which shows once the game is 1000x700: it
/// reaches the frame's last row and column.
///
/// Select makes the game 1000x700, Start 400x225; RetroPad B stops clearing
/// and A halves the picture as it is shown.
struct Square;

impl Game for Square {
    fn config() -> GameConfig {
        GameConfig {
            title: "Square",
            internal_resolution: uvec2(LOGICAL_WIDTH, LOGICAL_HEIGHT),
            input: InputConfig::default().with_actions(ACTIONS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.0, 0.0, 1.0));
        let layer = ctx.renderer.create_layer(LayerConfig::default())?;
        for (texel, position, side) in [
            ([255, 0, 0, 255], vec2(0.0, 0.0), 400.0),
            ([0, 255, 0, 255], vec2(900.0, 600.0), 100.0),
        ] {
            let image = ctx
                .renderer
                .create_image(ImageData::rgba8(1, 1, texel.to_vec())?)?;
            ctx.renderer.create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(layer)
                    .position(position)
                    .scale(vec2(side, side)),
            )?;
        }
        Ok(Self)
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        for (action, size) in [(GROW, ROUNDED), (SHRINK, SMALLER)] {
            if ctx.input.action(action).pressed() {
                let viewport = ctx.renderer.viewport().with_size(size);
                ctx.renderer.set_logical_viewport(viewport)?;
            }
        }
        if ctx.input.action(KEEP).pressed() {
            ctx.renderer.set_clear_mode(ClearMode::Never);
        }
        if ctx.input.action(DIM).pressed() {
            ctx.renderer
                .set_present_color(PresentColor::tint(Color::rgb(0.5, 0.5, 0.5)));
        }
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
    /// Every `SET_GEOMETRY`, taken or not.
    geometry_changes: Vec<Geometry>,
    av_requests: Vec<AvInfo>,
    shutdown: bool,
}

/// How the frontend answers.
#[derive(Clone, Copy)]
struct Frontend {
    /// The value of the core option "Output size"; `None` for a frontend
    /// that has no core options.
    output_size: Option<&'static CStr>,
    /// The value of the core option "Output quality".
    output_quality: Option<&'static CStr>,
    takes_geometry: bool,
    takes_av_info: bool,
}

const FRONTEND_DEFAULTS: Frontend = Frontend {
    output_size: None,
    output_quality: None,
    takes_geometry: true,
    takes_av_info: true,
};

static SERIAL: Mutex<()> = Mutex::new(());
static FRONTEND: Mutex<Frontend> = Mutex::new(FRONTEND_DEFAULTS);
/// RetroPad buttons held on port 1, one bit a button.
static BUTTONS: Mutex<u32> = Mutex::new(0);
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
    let frontend = *lock(&FRONTEND);
    match command {
        RETRO_ENVIRONMENT_GET_PREFERRED_HW_RENDER | RETRO_ENVIRONMENT_SET_HW_RENDER => false,
        GET_VARIABLE => {
            // SAFETY: libretro passes a `struct retro_variable *`.
            let variable = unsafe { &mut *data.cast::<Variable>() };
            // SAFETY: the core passes a NUL-terminated key.
            let key = unsafe { CStr::from_ptr(variable.key) };
            match (key.to_bytes(), frontend.output_size) {
                (b"rge_renderer", _) => {
                    variable.value = c"software".as_ptr();
                    true
                }
                (b"rge_output_size", Some(value)) => {
                    variable.value = value.as_ptr();
                    true
                }
                (b"rge_output_quality", _) => match frontend.output_quality {
                    Some(value) => {
                        variable.value = value.as_ptr();
                        true
                    }
                    None => false,
                },
                _ => false,
            }
        }
        SET_GEOMETRY => {
            // SAFETY: libretro passes a `struct retro_game_geometry *`.
            let geometry = unsafe { *data.cast::<Geometry>() };
            seen(|seen| seen.geometry_changes.push(geometry));
            frontend.takes_geometry
        }
        SET_SYSTEM_AV_INFO => {
            // SAFETY: libretro passes a `struct retro_system_av_info *`.
            let info = unsafe { *data.cast::<AvInfo>() };
            seen(|seen| seen.av_requests.push(info));
            frontend.takes_av_info
        }
        SHUTDOWN => {
            seen(|seen| seen.shutdown = true);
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
unsafe extern "C" fn input_state(port: u32, device: u32, _: u32, button: u32) -> i16 {
    let held = *lock(&BUTTONS);
    i16::from(port == 0 && device == JOYPAD && button < 16 && held & (1 << button) != 0)
}

/// A loaded core, unloaded when dropped. Holds the tests' lock.
struct Loaded {
    _serial: MutexGuard<'static, ()>,
}

/// Load the core without content, with the option "Output size" at
/// `output_size`, and give back what it announces.
fn load(output_size: Option<&'static CStr>) -> (Loaded, Geometry) {
    load_with(Frontend {
        output_size,
        ..FRONTEND_DEFAULTS
    })
}

fn load_with(frontend: Frontend) -> (Loaded, Geometry) {
    let serial = lock(&SERIAL);
    *lock(&FRONTEND) = frontend;
    *lock(&BUTTONS) = 0;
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

/// Hold `button` for one frame, then let it go.
fn press(button: u32) -> Frame {
    *lock(&BUTTONS) = 1 << button;
    let frame = last_frame();
    *lock(&BUTTONS) = 0;
    frame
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
fn the_cpu_draws_a_capped_frame_alike_whatever_the_output_quality() {
    let mut frames = Vec::new();
    for output_quality in [c"fast", c"smooth", c"sharp"] {
        let (_core, announced) = load_with(Frontend {
            output_size: Some(c"384"),
            output_quality: Some(output_quality),
            ..FRONTEND_DEFAULTS
        });
        assert_eq!(announced, whole(384, 216));
        frames.push(last_frame());
    }
    assert_eq!((frames[0].width, frames[0].height), (384, 216));
    assert!(
        frames.iter().all(|frame| frame.pixels == frames[0].pixels),
        "the CPU renderer ignores the option"
    );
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

#[test]
fn a_game_that_grows_past_the_cap_asks_once_and_fills_its_rounded_frame() {
    let (_core, announced) = load(Some(c"512"));
    assert_eq!(announced, whole(512, 288));
    // The frame that asks is drawn within what the frontend holds: its
    // 512x358 within 512x288 is 412x288 (288 * 512 / 358 = 411.9).
    let asking = press(RETROPAD_SELECT);
    assert_eq!((asking.width, asking.height), (412, 288));
    let requests = seen(|seen| seen.av_requests.clone());
    assert_eq!(requests.len(), 1);
    let requested = requests[0].geometry;
    assert_eq!((requested.base_width, requested.base_height), (512, 358));
    assert_eq!((requested.max_width, requested.max_height), (512, 358));
    assert_eq!(requested.aspect_ratio, 1000.0 / 700.0);
    let frame = last_frame();
    assert_eq!(
        (frame.width, frame.height, frame.pitch),
        (512, 358, 512 * 4)
    );
    // The scene fills the frame: the green square reaches the last column
    // and row, with no bar of a pixel beside it.
    assert_eq!(frame.at(0, 0), RED);
    assert_eq!(frame.at(511, 357), GREEN);
    assert_eq!(frame.at(511, 300), BLUE);
    assert_eq!(frame.at(455, 357), BLUE);
    last_frame();
    seen(|seen| assert_eq!(seen.av_requests.len(), 1, "asked again"));
}

#[test]
fn kept_frames_under_a_present_colour_at_a_capped_size() {
    let (_core, _) = load(Some(c"384"));
    press(RETROPAD_B);
    let dimmed = press(RETROPAD_A);
    for frame in [dimmed, last_frame(), last_frame()] {
        assert_eq!(
            (frame.width, frame.height, frame.pitch),
            (384, 216, 384 * 4)
        );
        assert_eq!(frame.at(10, 10), DIM_RED);
        assert_eq!(frame.at(383, 215), DIM_BLUE);
    }
}

#[test]
fn a_frontend_that_refuses_geometry_changes_still_gets_each_frame_at_its_size() {
    let (core, _) = load_with(Frontend {
        takes_geometry: false,
        ..FRONTEND_DEFAULTS
    });
    let first = last_frame();
    assert_eq!((first.width, first.height), (LOGICAL_WIDTH, LOGICAL_HEIGHT));
    let smaller = press(RETROPAD_START);
    assert_eq!(
        (smaller.width, smaller.height, smaller.pitch),
        (400, 225, 400 * 4)
    );
    for _ in 0..3 {
        let frame = last_frame();
        assert_eq!((frame.width, frame.height), (400, 225));
        assert_eq!(frame.at(10, 10), RED);
    }
    // A soft reset would announce the size again, but the frontend said no.
    retro_reset();
    let restarted = last_frame();
    assert_eq!(
        (restarted.width, restarted.height),
        (LOGICAL_WIDTH, LOGICAL_HEIGHT)
    );
    seen(|seen| {
        assert_eq!(
            seen.geometry_changes.len(),
            1,
            "asked again after a refusal"
        );
        assert!(seen.av_requests.is_empty());
        assert!(!seen.shutdown, "a refused geometry change stopped the game");
    });
    drop(core);
}
