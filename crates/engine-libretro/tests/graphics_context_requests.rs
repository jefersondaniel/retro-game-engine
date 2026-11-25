//! Which graphics context the core asks a frontend for, seen through the
//! exported libretro entry points and a frontend whose answers are scripted.
//!
//! A frontend can accept a context request at `SET_HW_RENDER` and fail only
//! later, when it creates the context: RetroArch for Android accepts an
//! OpenGL ES 3 request on a GPU that has only OpenGL ES 2.0, then cannot open
//! its video driver and exits. The core cannot fall back by then, so what it
//! asks for first is what decides whether it starts. These tests check the
//! requests made and the one accepted; no context is created.
//!
//! A frontend that accepts none is only an error when the person asked for
//! OpenGL: left on `auto` the core draws on the CPU, which `cpu_renderer.rs`
//! tests.
//!
//! The exported core and the environment callback are process-wide, so the
//! tests take `SERIAL` and run one at a time.

use engine_core::{FrameContext, Game};
use engine_libretro::__libretro::{
    HwContextType, RawHwRenderCallback, RETRO_ENVIRONMENT_GET_PREFERRED_HW_RENDER,
    RETRO_ENVIRONMENT_SET_HW_RENDER, RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS,
    RETRO_ENVIRONMENT_SET_PIXEL_FORMAT, RETRO_ENVIRONMENT_SET_SUPPORT_NO_GAME,
};
use std::{
    ffi::{c_char, c_void, CStr},
    sync::{Mutex, MutexGuard},
};

/// `RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY` in `libretro.h`; the wrapper
/// crate does not re-export it. A launch without content needs it.
const GET_SYSTEM_DIRECTORY: u32 = 9;
/// `RETRO_ENVIRONMENT_GET_VARIABLE`: the value of a core option.
const GET_VARIABLE: u32 = 15;

/// `struct retro_variable`.
#[repr(C)]
struct Variable {
    key: *const c_char,
    value: *const c_char,
}
/// Never read: the game starts only when a context is created.
const SYSTEM_DIRECTORY: &CStr = c"system";

struct EmptyGame;
impl Game for EmptyGame {
    fn new(_: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        Ok(Self)
    }
    fn frame(&mut self, _: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

engine_libretro::export_core!(EmptyGame);

/// How a frontend answers the core's context negotiation.
#[derive(Clone, Copy)]
struct ScriptedFrontend {
    /// What `GET_PREFERRED_HW_RENDER` reports; `None` when the call is
    /// unsupported.
    preferred: Option<HwContextType>,
    /// The call's return value: whether a context other than the preferred
    /// one may be requested. RetroArch returns false when the player turned
    /// driver switching off.
    allows_other_contexts: bool,
    /// The context types `SET_HW_RENDER` accepts.
    accepted: &'static [HwContextType],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ContextRequest {
    context_type: HwContextType,
    version_major: u32,
    version_minor: u32,
}

impl ContextRequest {
    const fn of(context_type: HwContextType) -> Self {
        Self::version(context_type, 0, 0)
    }
    const fn version(context_type: HwContextType, version_major: u32, version_minor: u32) -> Self {
        Self {
            context_type,
            version_major,
            version_minor,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Negotiation {
    loaded: bool,
    requests: Vec<ContextRequest>,
    accepted: Option<ContextRequest>,
}

static SERIAL: Mutex<()> = Mutex::new(());
static FRONTEND: Mutex<Option<ScriptedFrontend>> = Mutex::new(None);
static REQUESTS: Mutex<Vec<(ContextRequest, bool)>> = Mutex::new(Vec::new());

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

unsafe extern "C" fn environment(command: u32, data: *mut c_void) -> bool {
    let frontend = lock(&FRONTEND).expect("a test scripts the frontend before loading");
    match command {
        RETRO_ENVIRONMENT_GET_PREFERRED_HW_RENDER => match frontend.preferred {
            Some(context_type) => {
                // SAFETY: libretro passes an `enum retro_hw_context_type *`.
                unsafe { *data.cast::<HwContextType>() = context_type };
                frontend.allows_other_contexts
            }
            None => false,
        },
        RETRO_ENVIRONMENT_SET_HW_RENDER => {
            // SAFETY: libretro passes a `struct retro_hw_render_callback *`.
            let callback = unsafe { &*data.cast::<RawHwRenderCallback>() };
            let request = ContextRequest::version(
                callback.context_type,
                callback.version_major,
                callback.version_minor,
            );
            let accepted = frontend.accepted.contains(&callback.context_type);
            lock(&REQUESTS).push((request, accepted));
            accepted
        }
        // The core option "Renderer" set to OpenGL, in every test here: the
        // subject is which context is asked for, not whether one is.
        GET_VARIABLE => {
            // SAFETY: libretro passes a `struct retro_variable *` whose key
            // is NUL-terminated.
            let variable = unsafe { &mut *data.cast::<Variable>() };
            if unsafe { CStr::from_ptr(variable.key) } != c"rge_renderer" {
                return false;
            }
            variable.value = c"opengl".as_ptr();
            true
        }
        GET_SYSTEM_DIRECTORY => {
            // SAFETY: libretro passes a `const char **`.
            unsafe { *data.cast::<*const c_char>() = SYSTEM_DIRECTORY.as_ptr() };
            true
        }
        RETRO_ENVIRONMENT_SET_PIXEL_FORMAT
        | RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS
        | RETRO_ENVIRONMENT_SET_SUPPORT_NO_GAME => true,
        _ => false,
    }
}

/// Loads the core without content against `frontend`, as a frontend does
/// (`retro_set_environment`, `retro_init`, `retro_load_game`), then unloads it.
fn negotiate(frontend: ScriptedFrontend) -> Negotiation {
    let _serial = lock(&SERIAL);
    *lock(&FRONTEND) = Some(frontend);
    lock(&REQUESTS).clear();
    retro_set_environment(Some(environment));
    retro_init();
    let loaded = retro_load_game(std::ptr::null());
    retro_unload_game();
    retro_deinit();
    let requests = lock(&REQUESTS).clone();
    Negotiation {
        loaded,
        accepted: requests
            .iter()
            .find(|(_, accepted)| *accepted)
            .map(|(request, _)| *request),
        requests: requests.into_iter().map(|(request, _)| request).collect(),
    }
}

/// Every OpenGL ES request form. RetroArch built for OpenGL ES 3 accepts
/// each; a build for OpenGL ES 2 alone compiles the versioned form out.
const EVERY_OPENGL_ES_CONTEXT: &[HwContextType] = &[
    HwContextType::OpenGlEs2,
    HwContextType::OpenGlEs3,
    HwContextType::OpenGlEsVersion,
];

/// RetroArch built for OpenGL ES (Android) with its `gl` video driver:
/// it prefers "OpenGL", refuses desktop OpenGL, and accepts any OpenGL ES
/// request whether or not the GPU can create that version.
const RETROARCH_FOR_OPENGL_ES: ScriptedFrontend = ScriptedFrontend {
    preferred: Some(HwContextType::OpenGl),
    allows_other_contexts: true,
    accepted: EVERY_OPENGL_ES_CONTEXT,
};

#[test]
fn an_opengl_es_frontend_is_asked_for_opengl_es_2_before_3() {
    assert_eq!(
        negotiate(RETROARCH_FOR_OPENGL_ES),
        Negotiation {
            loaded: true,
            requests: vec![
                ContextRequest::of(HwContextType::OpenGl),
                ContextRequest::of(HwContextType::OpenGlEs2),
            ],
            accepted: Some(ContextRequest::of(HwContextType::OpenGlEs2)),
        }
    );
}

#[test]
fn an_opengl_es_frontend_without_driver_switching_is_asked_for_opengl_es_2_before_3() {
    assert_eq!(
        negotiate(ScriptedFrontend {
            allows_other_contexts: false,
            ..RETROARCH_FOR_OPENGL_ES
        }),
        Negotiation {
            loaded: true,
            requests: vec![
                ContextRequest::of(HwContextType::OpenGl),
                ContextRequest::of(HwContextType::OpenGlEs2),
            ],
            accepted: Some(ContextRequest::of(HwContextType::OpenGlEs2)),
        }
    );
}

#[test]
fn a_desktop_opengl_frontend_is_asked_for_desktop_opengl_only() {
    assert_eq!(
        negotiate(ScriptedFrontend {
            preferred: Some(HwContextType::OpenGl),
            allows_other_contexts: true,
            accepted: &[HwContextType::OpenGl],
        }),
        Negotiation {
            loaded: true,
            requests: vec![ContextRequest::of(HwContextType::OpenGl)],
            accepted: Some(ContextRequest::of(HwContextType::OpenGl)),
        }
    );
}

#[test]
fn a_frontend_that_prefers_opengl_es_3_gets_it_first() {
    assert_eq!(
        negotiate(ScriptedFrontend {
            preferred: Some(HwContextType::OpenGlEs3),
            allows_other_contexts: false,
            accepted: &[HwContextType::OpenGlEs3],
        }),
        Negotiation {
            loaded: true,
            requests: vec![ContextRequest::of(HwContextType::OpenGlEs3)],
            accepted: Some(ContextRequest::of(HwContextType::OpenGlEs3)),
        }
    );
}

#[test]
fn a_frontend_that_refuses_plain_opengl_es_2_is_asked_for_opengl_es_3_before_version_2_0() {
    assert_eq!(
        negotiate(ScriptedFrontend {
            preferred: None,
            allows_other_contexts: false,
            accepted: &[HwContextType::OpenGlEs3, HwContextType::OpenGlEsVersion],
        }),
        Negotiation {
            loaded: true,
            requests: vec![
                ContextRequest::of(HwContextType::OpenGl),
                ContextRequest::of(HwContextType::OpenGlEs2),
                ContextRequest::of(HwContextType::OpenGlEs3),
            ],
            accepted: Some(ContextRequest::of(HwContextType::OpenGlEs3)),
        }
    );
}

#[test]
fn every_rejected_request_falls_through_to_the_next_down_to_opengl_es_2_0_by_version() {
    assert_eq!(
        negotiate(ScriptedFrontend {
            preferred: None,
            allows_other_contexts: false,
            accepted: &[HwContextType::OpenGlEsVersion],
        }),
        Negotiation {
            loaded: true,
            requests: vec![
                ContextRequest::of(HwContextType::OpenGl),
                ContextRequest::of(HwContextType::OpenGlEs2),
                ContextRequest::of(HwContextType::OpenGlEs3),
                ContextRequest::version(HwContextType::OpenGlEsVersion, 2, 0),
            ],
            accepted: Some(ContextRequest::version(
                HwContextType::OpenGlEsVersion,
                2,
                0
            )),
        }
    );
}

#[test]
fn a_frontend_that_accepts_no_request_fails_the_load() {
    let negotiation = negotiate(ScriptedFrontend {
        preferred: None,
        allows_other_contexts: false,
        accepted: &[],
    });
    assert!(!negotiation.loaded);
    assert_eq!(negotiation.accepted, None);
    assert_eq!(negotiation.requests.len(), 4, "{negotiation:?}");
}
