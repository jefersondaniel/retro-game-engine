//! The CPU renderer through the exported libretro entry points, against a
//! frontend whose answers are scripted: which renderer a load ends up with,
//! and what the frontend is handed frame by frame.
//!
//! No graphics context exists here, which is the point: this is the path a
//! frontend with no OpenGL driver takes, and it needs no display to test.
//! The game draws a 4x2 picture with no two pixels in a row alike, so a
//! wrong byte order, pitch or row shows.
//!
//! The exported core and its callbacks are process-wide, so the tests take
//! `SERIAL` and run one at a time.

use engine_core::{
    uvec2, vec2, Color, FrameContext, Game, GameConfig, ImageData, LayerConfig, PresentColor,
    SpriteInit, SpriteSource,
};
use engine_libretro::__libretro::{
    RawHwRenderCallback, RETRO_ENVIRONMENT_GET_PREFERRED_HW_RENDER,
    RETRO_ENVIRONMENT_SET_HW_RENDER, RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS,
    RETRO_ENVIRONMENT_SET_PIXEL_FORMAT, RETRO_ENVIRONMENT_SET_SUPPORT_NO_GAME,
};
use std::{
    ffi::{c_char, c_void, CStr, CString},
    sync::{Mutex, MutexGuard},
};

// Environment calls the wrapper crate does not re-export, by their numbers
// in `libretro.h`.
const GET_CAN_DUPE: u32 = 3;
const SET_MESSAGE: u32 = 6;
const GET_SYSTEM_DIRECTORY: u32 = 9;
const GET_VARIABLE: u32 = 15;
const SET_GEOMETRY: u32 = 37;

/// `struct retro_variable`.
#[repr(C)]
struct Variable {
    key: *const c_char,
    value: *const c_char,
}

/// `struct retro_message`.
#[repr(C)]
struct Message {
    text: *const c_char,
    frames: u32,
}

const BLUE: u32 = 0x0000_00ff;
const RED: u32 = 0x00ff_0000;
const GREEN: u32 = 0x0000_ff00;
/// The picture: a blue viewport with a red and a green pixel in its top row.
const PICTURE: [u32; 8] = [BLUE, RED, GREEN, BLUE, BLUE, BLUE, BLUE, BLUE];
/// The picture through a present colour of one half.
const DIMMED: [u32; 8] = [
    0x0000_0080,
    0x0080_0000,
    0x0000_8000,
    0x0000_0080,
    0x0000_0080,
    0x0000_0080,
    0x0000_0080,
    0x0000_0080,
];

/// Draws the picture once, then asks for it to be repeated, dimming it on
/// its third frame only: frames 0 and 3 are the picture, frame 2 the dimmed
/// one, and nothing is drawn after frame 0.
struct Picture;

impl Game for Picture {
    fn config() -> GameConfig {
        GameConfig {
            title: "Picture",
            internal_resolution: uvec2(4, 2),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.0, 0.0, 1.0));
        let texels = vec![255, 0, 0, 255, 0, 255, 0, 255];
        let image = ctx.renderer.create_image(ImageData::rgba8(2, 1, texels)?)?;
        let layer = ctx.renderer.create_layer(LayerConfig::default())?;
        ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).position(vec2(1.0, 0.0)),
        )?;
        Ok(Self)
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if ctx.frame > 0 {
            ctx.renderer.repeat_frame();
        }
        ctx.renderer.set_present_color(match ctx.frame {
            2 => PresentColor::tint(Color::rgb(0.5, 0.5, 0.5)),
            _ => PresentColor::identity(),
        });
        Ok(())
    }
}

engine_libretro::export_core!(Picture);

/// How the frontend answers.
#[derive(Clone, Copy)]
struct Frontend {
    /// The value of the core option "Renderer"; `None` for a frontend that
    /// has no core options.
    renderer: Option<&'static CStr>,
    /// Whether every OpenGL context request is accepted.
    offers_opengl: bool,
    /// Whether a frame may be sent as a duplicate of the last.
    takes_duplicates: bool,
}

const NO_OPENGL: Frontend = Frontend {
    renderer: None,
    offers_opengl: false,
    takes_duplicates: true,
};

/// One call of the video callback.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Frame {
    /// A frame of pixels, their top bytes dropped, with its row length.
    Pixels {
        pixels: Vec<u32>,
        width: u32,
        pitch: usize,
    },
    /// "The same as the last one."
    Duplicate,
    /// "It is in the hardware framebuffer": never right on the CPU path.
    Hardware,
}

fn picture(pixels: [u32; 8]) -> Frame {
    Frame::Pixels {
        pixels: pixels.to_vec(),
        width: 4,
        pitch: 16,
    }
}

/// What the core did with the frontend.
#[derive(Default)]
struct Seen {
    context_requests: usize,
    frames: Vec<Frame>,
    messages: Vec<String>,
    geometry_changes: usize,
}

static SERIAL: Mutex<()> = Mutex::new(());
static FRONTEND: Mutex<Option<Frontend>> = Mutex::new(None);
static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn seen<T>(read: impl FnOnce(&mut Seen) -> T) -> T {
    read(lock(&SEEN).get_or_insert_with(Seen::default))
}

/// A directory of this test run's own for the game's files.
fn system_directory() -> CString {
    CString::new(env!("CARGO_TARGET_TMPDIR")).unwrap()
}

unsafe extern "C" fn environment(command: u32, data: *mut c_void) -> bool {
    let frontend = lock(&FRONTEND).expect("a test scripts the frontend before loading");
    match command {
        RETRO_ENVIRONMENT_GET_PREFERRED_HW_RENDER => false,
        RETRO_ENVIRONMENT_SET_HW_RENDER => {
            // SAFETY: libretro passes a `struct retro_hw_render_callback *`.
            let _ = unsafe { &*data.cast::<RawHwRenderCallback>() };
            seen(|seen| seen.context_requests += 1);
            frontend.offers_opengl
        }
        GET_VARIABLE => {
            // SAFETY: libretro passes a `struct retro_variable *`.
            let variable = unsafe { &mut *data.cast::<Variable>() };
            // SAFETY: the core passes a NUL-terminated key.
            let key = unsafe { CStr::from_ptr(variable.key) };
            match (key.to_bytes(), frontend.renderer) {
                (b"rge_renderer", Some(value)) => {
                    variable.value = value.as_ptr();
                    true
                }
                _ => false,
            }
        }
        GET_CAN_DUPE => {
            // SAFETY: libretro passes a `bool *`.
            unsafe { *data.cast::<bool>() = frontend.takes_duplicates };
            true
        }
        SET_MESSAGE => {
            // SAFETY: libretro passes a `struct retro_message *` whose text
            // is NUL-terminated.
            let text = unsafe { CStr::from_ptr((*data.cast::<Message>()).text) };
            seen(|seen| seen.messages.push(text.to_string_lossy().into_owned()));
            true
        }
        SET_GEOMETRY => {
            seen(|seen| seen.geometry_changes += 1);
            true
        }
        GET_SYSTEM_DIRECTORY => {
            // Leaked: the frontend's string must outlive the call, and a
            // test process ends soon enough.
            let directory = Box::leak(system_directory().into_boxed_c_str());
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
    let frame = if data.is_null() {
        Frame::Duplicate
    } else if data as usize == usize::MAX {
        // `RETRO_HW_FRAME_BUFFER_VALID` is `(void *)-1`.
        Frame::Hardware
    } else {
        assert_eq!(data as usize % 4, 0, "XRGB8888 is read a word a pixel");
        let mut pixels = Vec::new();
        for row in 0..height as usize {
            // SAFETY: the core hands over `height` rows `pitch` bytes apart,
            // each holding `width` aligned words.
            let words = unsafe {
                std::slice::from_raw_parts(data.byte_add(row * pitch).cast::<u32>(), width as usize)
            };
            pixels.extend(words.iter().map(|word| word & 0x00ff_ffff));
        }
        Frame::Pixels {
            pixels,
            width,
            pitch,
        }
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

/// Start the core against `frontend` and load it without content, as a
/// frontend does. `None` when the load fails.
fn load(frontend: Frontend) -> Option<Loaded> {
    let serial = lock(&SERIAL);
    *lock(&FRONTEND) = Some(frontend);
    *lock(&SEEN) = None;
    retro_set_environment(Some(environment));
    retro_set_video_refresh(Some(video));
    retro_set_audio_sample_batch(Some(audio));
    retro_set_input_poll(Some(input_poll));
    retro_set_input_state(Some(input_state));
    retro_init();
    if retro_load_game(std::ptr::null()) {
        return Some(Loaded { _serial: serial });
    }
    retro_unload_game();
    retro_deinit();
    None
}

impl Drop for Loaded {
    fn drop(&mut self) {
        retro_unload_game();
        retro_deinit();
    }
}

impl Loaded {
    /// Run `count` frames and give back what the video callback got.
    fn frames(&self, count: usize) -> Vec<Frame> {
        seen(|seen| seen.frames.clear());
        for _ in 0..count {
            retro_run();
        }
        seen(|seen| seen.frames.clone())
    }

    /// Unload and load again in the same process, as a frontend closing one
    /// game and opening another does, against a frontend that now answers
    /// as `frontend`.
    fn reload(&self, frontend: Frontend) -> bool {
        retro_unload_game();
        *lock(&FRONTEND) = Some(frontend);
        *lock(&SEEN) = None;
        retro_load_game(std::ptr::null())
    }
}

/// Five frames of the game: the picture, a repeat, the dimmed picture, the
/// picture again, a repeat.
fn five_frames_with_duplicates() -> Vec<Frame> {
    vec![
        picture(PICTURE),
        Frame::Duplicate,
        // A repeat the renderer did not draw, and still not a duplicate:
        // what the frontend holds is not what should be on screen.
        picture(DIMMED),
        picture(PICTURE),
        Frame::Duplicate,
    ]
}

#[test]
fn a_frontend_with_no_opengl_gets_frames_from_the_cpu() {
    let core = load(NO_OPENGL).expect("the load falls back to the CPU renderer");
    assert_eq!(core.frames(5), five_frames_with_duplicates());
    seen(|seen| {
        // Every context request was tried first.
        assert_eq!(seen.context_requests, 4);
        // And the person playing is told, once.
        assert_eq!(seen.messages.len(), 1, "{:?}", seen.messages);
        assert!(seen.messages[0].contains("CPU"), "{:?}", seen.messages);
    });
}

#[test]
fn the_cpu_renderer_asked_for_asks_the_frontend_for_no_context() {
    let frontend = Frontend {
        renderer: Some(c"software"),
        offers_opengl: true,
        ..NO_OPENGL
    };
    let core = load(frontend).expect("the CPU renderer needs nothing from the frontend");
    assert_eq!(core.frames(5), five_frames_with_duplicates());
    seen(|seen| {
        assert_eq!(seen.context_requests, 0);
        // A choice is not announced; a fallback is.
        assert!(seen.messages.is_empty(), "{:?}", seen.messages);
    });
}

#[test]
fn opengl_asked_for_and_refused_fails_the_load() {
    let frontend = Frontend {
        renderer: Some(c"opengl"),
        ..NO_OPENGL
    };
    assert!(load(frontend).is_none());
    seen(|seen| {
        assert_eq!(seen.context_requests, 4);
        assert!(seen.frames.is_empty());
    });
}

#[test]
fn a_frontend_that_takes_no_duplicates_gets_every_frame() {
    let frontend = Frontend {
        takes_duplicates: false,
        ..NO_OPENGL
    };
    let core = load(frontend).unwrap();
    let frames = [PICTURE, PICTURE, DIMMED, PICTURE, PICTURE].map(picture);
    assert_eq!(core.frames(5), frames);
}

#[test]
fn a_reset_starts_the_game_again_on_the_cpu() {
    let core = load(NO_OPENGL).unwrap();
    assert_eq!(core.frames(3).last(), Some(&picture(DIMMED)));
    retro_reset();
    // The game counts its frames from the start again, and its first frame
    // is sent whole though the last frame sent was the same size.
    assert_eq!(core.frames(5), five_frames_with_duplicates());
    seen(|seen| assert_eq!(seen.geometry_changes, 1));
}

#[test]
fn each_load_chooses_its_renderer_again() {
    let core = load(NO_OPENGL).unwrap();
    assert_eq!(core.frames(1), [picture(PICTURE)]);
    // The same frontend, now offering OpenGL: the core takes it and says
    // nothing. (No frame is run: a frontend creates the context first, and
    // there is none here.)
    let offers = Frontend {
        offers_opengl: true,
        ..NO_OPENGL
    };
    assert!(core.reload(offers));
    seen(|seen| {
        assert_eq!(seen.context_requests, 1);
        assert!(seen.messages.is_empty(), "{:?}", seen.messages);
        assert!(seen.frames.is_empty());
    });
    // And back: nothing of the OpenGL load is left over.
    assert!(core.reload(NO_OPENGL));
    assert_eq!(core.frames(5), five_frames_with_duplicates());
}
