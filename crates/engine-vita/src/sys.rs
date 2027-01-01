//! The system calls this host makes, declared by hand from VitaSDK's headers.
//!
//! Only what is used is here. The stub libraries named in the `link`
//! attributes come with VitaSDK and hold no code of Sony's: they tell the
//! loader which system module each function is in. Enumerations are plain
//! integers, since the system may return values the headers do not name.

use std::ffi::{c_char, c_int, c_uint, c_void};

/// The panel, in pixels.
pub(crate) const SCREEN_WIDTH: u32 = 960;
pub(crate) const SCREEN_HEIGHT: u32 = 544;

pub(crate) type Uid = c_int;

// Memory.
pub(crate) const MEMORY_MAIN_UNCACHED: u32 = 0x0C20_8060;
pub(crate) const MEMORY_VIDEO: u32 = 0x0940_8060;
/// Main memory in one piece, which the display can read. A program has a small share.
pub(crate) const MEMORY_MAIN_CONTIGUOUS: u32 = 0x0D80_8060;

// GXM: opaque objects.
macro_rules! opaque {
    ($($name:ident),*) => {$(
        #[repr(C)]
        pub(crate) struct $name {
            _private: [u8; 0],
        }
    )*};
}
opaque!(
    Context,
    RenderTarget,
    SyncObject,
    ShaderPatcher,
    ShaderPatcherId,
    VertexProgram,
    FragmentProgram
);

pub(crate) const GXM_READ_WRITE: c_int = 3;

pub(crate) const PARAMETER_BUFFER_BYTES: u32 = 16 * 1024 * 1024;
pub(crate) const CONTEXT_HOST_BYTES: usize = 2 * 1024;
pub(crate) const VDM_RING_BYTES: usize = 128 * 1024;
pub(crate) const VERTEX_RING_BYTES: usize = 2 * 1024 * 1024;
pub(crate) const FRAGMENT_RING_BYTES: usize = 512 * 1024;
pub(crate) const FRAGMENT_USSE_RING_BYTES: usize = 16 * 1024;

pub(crate) const COLOR_FORMAT_A8B8G8R8: u32 = 0;
pub(crate) const ATTRIBUTE_F32: u8 = 9;
pub(crate) const TEXTURE_FORMAT_RGBA8: u32 = 0x0C00_0000;
/// The same bytes, read as if every alpha were 1.
pub(crate) const TEXTURE_FORMAT_RGBX8: u32 = 0x0C00_4000;
pub(crate) const TEXTURE_FORMAT_P8: u32 = 0x9500_0000;
pub(crate) const ADDRESS_REPEAT: u32 = 0;
pub(crate) const ADDRESS_CLAMP: u32 = 2;
pub(crate) const FILTER_POINT: u32 = 0;
pub(crate) const FILTER_LINEAR: u32 = 1;
pub(crate) const DEPTH_FUNC_ALWAYS: u32 = 0x01C0_0000;
pub(crate) const DEPTH_WRITE_DISABLED: u32 = 0x0010_0000;
pub(crate) const OUTPUT_UCHAR4: u32 = 1;

pub(crate) const BLEND_ADD: u8 = 1;
pub(crate) const BLEND_REVERSE_SUBTRACT: u8 = 3;
pub(crate) const FACTOR_ONE: u8 = 1;
pub(crate) const FACTOR_ONE_MINUS_SRC_ALPHA: u8 = 5;
pub(crate) const FACTOR_DST_COLOR: u8 = 6;
pub(crate) const COLOR_MASK_ALL: u8 = 0xf;

#[repr(C)]
pub(crate) struct InitializeParams {
    pub flags: u32,
    pub display_queue_max_pending: u32,
    pub display_queue_callback: extern "C" fn(*const c_void),
    pub display_queue_data_size: u32,
    pub parameter_buffer_size: u32,
}

#[repr(C)]
pub(crate) struct ContextParams {
    pub host: *mut c_void,
    pub host_size: u32,
    pub vdm_ring: *mut c_void,
    pub vdm_ring_size: u32,
    pub vertex_ring: *mut c_void,
    pub vertex_ring_size: u32,
    pub fragment_ring: *mut c_void,
    pub fragment_ring_size: u32,
    pub fragment_usse_ring: *mut c_void,
    pub fragment_usse_ring_size: u32,
    pub fragment_usse_offset: u32,
}

#[repr(C)]
pub(crate) struct RenderTargetParams {
    pub flags: u32,
    pub width: u16,
    pub height: u16,
    pub scenes_per_frame: u16,
    pub multisample_mode: u16,
    pub multisample_locations: u32,
    pub driver_memory: Uid,
}

#[repr(C)]
pub(crate) struct ShaderPatcherParams {
    pub user_data: *mut c_void,
    pub host_alloc: extern "C" fn(*mut c_void, u32) -> *mut c_void,
    pub host_free: extern "C" fn(*mut c_void, *mut c_void),
    pub buffer_alloc: *const c_void,
    pub buffer_free: *const c_void,
    pub buffer: *mut c_void,
    pub buffer_size: u32,
    pub vertex_usse_alloc: *const c_void,
    pub vertex_usse_free: *const c_void,
    pub vertex_usse: *mut c_void,
    pub vertex_usse_size: u32,
    pub vertex_usse_offset: u32,
    pub fragment_usse_alloc: *const c_void,
    pub fragment_usse_free: *const c_void,
    pub fragment_usse: *mut c_void,
    pub fragment_usse_size: u32,
    pub fragment_usse_offset: u32,
}

/// Bit fields, packed by `BlendInfo::new`.
#[repr(transparent)]
pub(crate) struct BlendInfo([u8; 4]);

impl BlendInfo {
    /// The alpha channel always adds, source over destination.
    pub(crate) const fn new(equation: u8, source: u8, destination: u8) -> Self {
        Self([
            COLOR_MASK_ALL,
            equation | BLEND_ADD << 4,
            source | destination << 4,
            FACTOR_ONE | FACTOR_ONE_MINUS_SRC_ALPHA << 4,
        ])
    }
}

#[repr(C)]
pub(crate) struct VertexAttribute {
    pub stream: u16,
    pub offset: u16,
    pub format: u8,
    pub components: u8,
    pub register: u16,
}

#[repr(C)]
pub(crate) struct VertexStream {
    pub stride: u16,
    pub index_source: u16,
}

/// The texture unit's control words.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Texture([u32; 4]);

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct ColorSurface([u32; 12]);

impl ColorSurface {
    pub(crate) const EMPTY: Self = Self([0; 12]);
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct DepthStencilSurface([u32; 5]);

impl DepthStencilSurface {
    pub(crate) const EMPTY: Self = Self([0; 5]);
}

#[repr(C)]
pub(crate) struct Notification {
    pub address: *mut u32,
    pub value: u32,
}

#[cfg(target_pointer_width = "32")]
const _: () = {
    assert!(size_of::<InitializeParams>() == 0x14);
    assert!(size_of::<ContextParams>() == 0x2c);
    assert!(size_of::<RenderTargetParams>() == 0x14);
    assert!(size_of::<ShaderPatcherParams>() == 0x44);
    assert!(size_of::<ColorSurface>() == 0x30);
    assert!(size_of::<DepthStencilSurface>() == 0x14);
    assert!(size_of::<DisplayFrame>() == 0x18);
    assert!(size_of::<ControllerData>() == 0x20);
    assert!(size_of::<TouchData>() == 0x90);
};

#[link(name = "SceGxm_stub")]
extern "C" {
    pub(crate) fn sceGxmInitialize(params: *const InitializeParams) -> c_int;
    pub(crate) fn sceGxmMapMemory(base: *mut c_void, size: u32, attributes: c_int) -> c_int;
    pub(crate) fn sceGxmUnmapMemory(base: *mut c_void) -> c_int;
    pub(crate) fn sceGxmMapVertexUsseMemory(
        base: *mut c_void,
        size: u32,
        offset: *mut u32,
    ) -> c_int;
    pub(crate) fn sceGxmMapFragmentUsseMemory(
        base: *mut c_void,
        size: u32,
        offset: *mut u32,
    ) -> c_int;
    pub(crate) fn sceGxmCreateContext(
        params: *const ContextParams,
        context: *mut *mut Context,
    ) -> c_int;
    pub(crate) fn sceGxmDestroyContext(context: *mut Context) -> c_int;
    pub(crate) fn sceGxmCreateRenderTarget(
        params: *const RenderTargetParams,
        target: *mut *mut RenderTarget,
    ) -> c_int;
    pub(crate) fn sceGxmDestroyRenderTarget(target: *mut RenderTarget) -> c_int;
    pub(crate) fn sceGxmSyncObjectCreate(sync: *mut *mut SyncObject) -> c_int;
    pub(crate) fn sceGxmColorSurfaceInit(
        surface: *mut ColorSurface,
        format: u32,
        kind: u32,
        scale_mode: u32,
        register_size: u32,
        width: u32,
        height: u32,
        stride_in_pixels: u32,
        data: *mut c_void,
    ) -> c_int;
    pub(crate) fn sceGxmDepthStencilSurfaceInitDisabled(surface: *mut DepthStencilSurface)
        -> c_int;
    pub(crate) fn sceGxmProgramCheck(program: *const c_void) -> c_int;
    pub(crate) fn sceGxmShaderPatcherCreate(
        params: *const ShaderPatcherParams,
        patcher: *mut *mut ShaderPatcher,
    ) -> c_int;
    pub(crate) fn sceGxmShaderPatcherRegisterProgram(
        patcher: *mut ShaderPatcher,
        program: *const c_void,
        id: *mut *mut ShaderPatcherId,
    ) -> c_int;
    pub(crate) fn sceGxmShaderPatcherCreateVertexProgram(
        patcher: *mut ShaderPatcher,
        id: *mut ShaderPatcherId,
        attributes: *const VertexAttribute,
        attribute_count: u32,
        streams: *const VertexStream,
        stream_count: u32,
        program: *mut *mut VertexProgram,
    ) -> c_int;
    pub(crate) fn sceGxmShaderPatcherCreateFragmentProgram(
        patcher: *mut ShaderPatcher,
        id: *mut ShaderPatcherId,
        output_format: u32,
        multisample_mode: u32,
        blend: *const BlendInfo,
        vertex_program: *const c_void,
        program: *mut *mut FragmentProgram,
    ) -> c_int;
    pub(crate) fn sceGxmBeginScene(
        context: *mut Context,
        flags: u32,
        target: *const RenderTarget,
        valid_region: *const c_void,
        vertex_sync: *mut SyncObject,
        fragment_sync: *mut SyncObject,
        color: *const ColorSurface,
        depth_stencil: *const DepthStencilSurface,
    ) -> c_int;
    pub(crate) fn sceGxmEndScene(
        context: *mut Context,
        vertex_done: *const Notification,
        fragment_done: *const Notification,
    ) -> c_int;
    pub(crate) fn sceGxmSetViewport(
        context: *mut Context,
        x_offset: f32,
        x_scale: f32,
        y_offset: f32,
        y_scale: f32,
        z_offset: f32,
        z_scale: f32,
    );
    pub(crate) fn sceGxmSetFrontDepthFunc(context: *mut Context, function: u32);
    pub(crate) fn sceGxmSetFrontDepthWriteEnable(context: *mut Context, mode: u32);
    pub(crate) fn sceGxmSetCullMode(context: *mut Context, mode: u32);
    pub(crate) fn sceGxmSetVertexProgram(context: *mut Context, program: *const VertexProgram);
    pub(crate) fn sceGxmSetFragmentProgram(context: *mut Context, program: *const FragmentProgram);
    pub(crate) fn sceGxmSetVertexStream(
        context: *mut Context,
        stream: u32,
        data: *const c_void,
    ) -> c_int;
    pub(crate) fn sceGxmSetFragmentTexture(
        context: *mut Context,
        unit: u32,
        texture: *const Texture,
    ) -> c_int;
    pub(crate) fn sceGxmDraw(
        context: *mut Context,
        primitive: u32,
        index_format: u32,
        indices: *const c_void,
        count: u32,
    ) -> c_int;
    pub(crate) fn sceGxmFinish(context: *mut Context);
    pub(crate) fn sceGxmGetNotificationRegion() -> *mut u32;
    pub(crate) fn sceGxmNotificationWait(notification: *const Notification) -> c_int;
    pub(crate) fn sceGxmDisplayQueueAddEntry(
        shown: *mut SyncObject,
        next: *mut SyncObject,
        data: *const c_void,
    ) -> c_int;
    pub(crate) fn sceGxmDisplayQueueFinish() -> c_int;
    pub(crate) fn sceGxmTextureInitLinear(
        texture: *mut Texture,
        data: *const c_void,
        format: u32,
        width: u32,
        height: u32,
        mip_count: u32,
    ) -> c_int;
    pub(crate) fn sceGxmTextureSetMinFilter(texture: *mut Texture, filter: u32) -> c_int;
    pub(crate) fn sceGxmTextureSetMagFilter(texture: *mut Texture, filter: u32) -> c_int;
    pub(crate) fn sceGxmTextureSetUAddrMode(texture: *mut Texture, mode: u32) -> c_int;
    pub(crate) fn sceGxmTextureSetVAddrMode(texture: *mut Texture, mode: u32) -> c_int;
    pub(crate) fn sceGxmTextureSetPalette(texture: *mut Texture, palette: *const c_void) -> c_int;
}

/// A frame buffer for the display to scan out.
#[repr(C)]
pub(crate) struct DisplayFrame {
    pub size: u32,
    pub base: *mut c_void,
    pub pitch_in_pixels: u32,
    /// 0: red, green, blue, alpha bytes.
    pub pixel_format: u32,
    pub width: u32,
    pub height: u32,
}

impl DisplayFrame {
    /// `base` holds a pixel of four bytes for each of the panel's.
    pub(crate) const fn whole_screen(base: *mut c_void) -> Self {
        Self {
            size: size_of::<Self>() as u32,
            base,
            pitch_in_pixels: SCREEN_WIDTH,
            pixel_format: 0,
            width: SCREEN_WIDTH,
            height: SCREEN_HEIGHT,
        }
    }
}

pub(crate) const DISPLAY_AT_NEXT_VBLANK: u32 = 1;

#[link(name = "SceDisplay_stub")]
extern "C" {
    pub(crate) fn sceDisplaySetFrameBuf(frame: *const DisplayFrame, sync: u32) -> c_int;
    pub(crate) fn sceDisplayWaitVblankStart() -> c_int;
}

#[link(name = "SceSysmem_stub")]
extern "C" {
    pub(crate) fn sceKernelAllocMemBlock(
        name: *const c_char,
        kind: u32,
        size: u32,
        options: *const c_void,
    ) -> Uid;
    pub(crate) fn sceKernelGetMemBlockBase(block: Uid, base: *mut *mut c_void) -> c_int;
    pub(crate) fn sceKernelFreeMemBlock(block: Uid) -> c_int;
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct ControllerData {
    pub time: u64,
    pub buttons: u32,
    pub left: [u8; 2],
    pub right: [u8; 2],
    /// Pressures and unused bytes.
    pub rest: [u8; 16],
}

/// The bits of `buttons` a player presses. Higher ones tell of the headphones, the
/// volume and the system's own button.
pub(crate) const ANY_BUTTON: u32 = 0xFFFF;
pub(crate) const CONTROLLER_ANALOG_WIDE: c_int = 2;

#[link(name = "SceCtrl_stub")]
extern "C" {
    pub(crate) fn sceCtrlSetSamplingMode(mode: c_int) -> c_int;
    pub(crate) fn sceCtrlPeekBufferPositive(
        port: c_int,
        data: *mut ControllerData,
        count: c_int,
    ) -> c_int;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct TouchReport {
    pub id: u8,
    pub force: u8,
    pub x: i16,
    pub y: i16,
    pub rest: [u8; 10],
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct TouchData {
    pub time: u64,
    pub status: u32,
    pub count: u32,
    pub reports: [TouchReport; TOUCH_REPORTS],
}

pub(crate) const TOUCH_REPORTS: usize = 8;
pub(crate) const TOUCH_FRONT: u32 = 0;
pub(crate) const TOUCH_START: u32 = 1;

#[link(name = "SceTouch_stub")]
extern "C" {
    pub(crate) fn sceTouchSetSamplingState(port: u32, state: u32) -> c_int;
    pub(crate) fn sceTouchPeek(port: u32, data: *mut TouchData, count: u32) -> c_int;
}

pub(crate) const AUDIO_PORT_MUSIC: c_int = 1;
pub(crate) const AUDIO_MONO: c_int = 0;
pub(crate) const AUDIO_STEREO: c_int = 1;

#[link(name = "SceAudio_stub")]
extern "C" {
    pub(crate) fn sceAudioOutOpenPort(
        kind: c_int,
        frames: c_int,
        rate: c_int,
        mode: c_int,
    ) -> c_int;
    pub(crate) fn sceAudioOutOutput(port: c_int, samples: *const c_void) -> c_int;
    pub(crate) fn sceAudioOutReleasePort(port: c_int) -> c_int;
}

#[link(name = "SceLibKernel_stub")]
extern "C" {
    pub(crate) fn sceClibPrintf(format: *const c_char, ...) -> c_int;
}

/// The calling thread, where a call takes one.
const THREAD_SELF: Uid = 0;
/// How urgent the threads are that matter most; less is more urgent. Every other
/// thread of a Rust program has 159, and one that is ready runs until it waits: at
/// 160, where a program starts, the game would stand still while others decode.
pub(crate) const PRIORITY_SOUND: c_int = 157;
pub(crate) const PRIORITY_GAME: c_int = 158;

#[link(name = "SceKernelThreadMgr_stub")]
extern "C" {
    fn sceKernelChangeThreadPriority(thread: Uid, priority: c_int) -> c_int;
}

/// Make the calling thread as urgent as `priority`. It works without, only worse.
pub(crate) fn set_priority(priority: c_int) {
    // SAFETY: takes numbers only.
    let result = unsafe { sceKernelChangeThreadPriority(THREAD_SELF, priority) };
    if let Err(error) = check("sceKernelChangeThreadPriority", result) {
        engine_core::log::warn!("{error:#}");
    }
}

#[link(name = "SceProcessmgr_stub")]
extern "C" {
    /// Tell the system someone is playing, so the screen stays on.
    pub(crate) fn sceKernelPowerTick(kind: c_uint) -> c_int;
}

// In MHz.
#[link(name = "ScePower_stub")]
extern "C" {
    pub(crate) fn scePowerSetArmClockFrequency(frequency: c_int) -> c_int;
    pub(crate) fn scePowerSetBusClockFrequency(frequency: c_int) -> c_int;
    pub(crate) fn scePowerSetGpuClockFrequency(frequency: c_int) -> c_int;
    pub(crate) fn scePowerSetGpuXbarClockFrequency(frequency: c_int) -> c_int;
    pub(crate) fn scePowerGetArmClockFrequency() -> c_int;
    pub(crate) fn scePowerGetGpuClockFrequency() -> c_int;
}

/// newlib's `struct mallinfo`, in bytes.
#[repr(C)]
struct HeapUse {
    taken_from_the_heap: usize,
    unused: [usize; 6],
    allocated: usize,
    free: usize,
    releasable: usize,
}

/// What can still be allocated from the C heap.
pub(crate) fn available_heap_bytes() -> u64 {
    // SAFETY: takes nothing; the C library locks its heap for it.
    let allocated = unsafe { mallinfo() }.allocated as u64;
    u64::from(crate::_newlib_heap_size_user).saturating_sub(allocated)
}

extern "C" {
    fn mallinfo() -> HeapUse;
    pub(crate) fn malloc(size: usize) -> *mut c_void;
    pub(crate) fn free(memory: *mut c_void);
}

/// Turn a system error code into an error that names the call.
pub(crate) fn check(call: &str, code: c_int) -> anyhow::Result<c_int> {
    anyhow::ensure!(code >= 0, "{call} failed: {code:#010x}");
    Ok(code)
}
