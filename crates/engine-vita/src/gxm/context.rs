//! The GXM context: what is set up once, scenes, and showing a frame.
//!
//! Three frame buffers go round: one on the screen, one waiting for the next
//! vertical blank and one being drawn. `show` hands a finished frame to GXM's
//! display queue, whose callback runs on a system thread once the GPU has
//! drawn it, and which makes the game wait when it gets ahead of the screen.
//! That wait is what paces the game.
//!
//! The GPU runs behind the CPU by up to `FRAMES_IN_FLIGHT` frames. Memory a
//! frame reads is written again only once that frame is known to be drawn:
//! each ends by writing its number to a word the CPU can wait on.
//!
//! There is one context a process, destroyed with `Gxm` or when `Gxm::new` fails
//! after making it. Its rings, shader code and frame buffers are never freed: the
//! screen goes on showing the last frame, and a context that failed half way must
//! not find its memory gone before the reason is printed.

use std::ffi::c_void;
use std::mem::offset_of;

use anyhow::Result;
use engine_core::UVec2;

use super::memory::{GpuMemory, Place};
use crate::geometry::Vertex;
use crate::gxp;
use crate::sys::{self, check};

pub(crate) const FRAMES_IN_FLIGHT: usize = 2;
const FRAME_BUFFERS: usize = 3;
const SCREEN_BYTES: usize = (sys::SCREEN_WIDTH * sys::SCREEN_HEIGHT * 4) as usize;
/// Room for the patched shader programs; there are six small ones.
const PATCHER_BYTES: usize = 64 * 1024;

/// How a draw combines with what is under it. The texels are premultiplied,
/// so each is one setting of the fixed blend stage; which weights `ColorTerms`
/// carries makes `Over` serve `AlphaSrcDst` as well.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Blend {
    Replace,
    Over,
    Add,
    Subtract,
    Multiply,
}

impl Blend {
    const ALL: [Self; 5] = [
        Self::Replace,
        Self::Over,
        Self::Add,
        Self::Subtract,
        Self::Multiply,
    ];

    /// `None` writes the source as it is.
    fn info(self) -> Option<sys::BlendInfo> {
        use sys::*;
        let (equation, source, destination) = match self {
            Self::Replace => return None,
            Self::Over => (BLEND_ADD, FACTOR_ONE, FACTOR_ONE_MINUS_SRC_ALPHA),
            Self::Add => (BLEND_ADD, FACTOR_ONE, FACTOR_ONE),
            Self::Subtract => (BLEND_REVERSE_SUBTRACT, FACTOR_ONE, FACTOR_ONE),
            Self::Multiply => (BLEND_ADD, FACTOR_DST_COLOR, FACTOR_ONE_MINUS_SRC_ALPHA),
        };
        Some(BlendInfo::new(equation, source, destination))
    }
}

/// An image the GPU can draw into.
pub(crate) struct Target {
    pub size: UVec2,
    pub memory: GpuMemory,
    target: *mut sys::RenderTarget,
    surface: sys::ColorSurface,
}

impl Target {
    /// Texture rows are a multiple of this many texels apart, and a target
    /// is read back as a texture.
    pub(crate) const ROW_STEP: u32 = 8;

    pub(crate) fn new(size: UVec2) -> Result<Self> {
        let stride = size.x.next_multiple_of(Self::ROW_STEP);
        let memory = GpuMemory::for_texture((stride * size.y * 4) as usize)?;
        let surface = color_surface(size, stride, memory.base())?;
        Ok(Self {
            size,
            target: render_target(size)?,
            memory,
            surface,
        })
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        // SAFETY: made by `new`; the owner waited for the GPU.
        unsafe { sys::sceGxmDestroyRenderTarget(self.target) };
    }
}

struct FrameBuffer {
    base: *mut c_void,
    surface: sys::ColorSurface,
    sync: *mut sys::SyncObject,
}

/// What the display queue hands its callback.
#[repr(C)]
struct Shown {
    base: *mut c_void,
}

/// The context, destroyed when dropped.
struct Context(*mut sys::Context);

impl Drop for Context {
    fn drop(&mut self) {
        // At exit the C library gives back the whole heap, and the context's own
        // records are in it: one still alive would be left without them.
        // SAFETY: made by `Gxm::new` and outside a scene. Only its owner draws with
        // it and queues frames, and the owner is going.
        let destroyed = unsafe {
            sys::sceGxmFinish(self.0);
            sys::sceGxmDisplayQueueFinish();
            sys::sceGxmDestroyContext(self.0)
        };
        if let Err(error) = check("sceGxmDestroyContext", destroyed) {
            engine_core::log::warn!("{error:#}");
        }
    }
}

pub(crate) struct Gxm {
    context: Context,
    vertex_program: *mut sys::VertexProgram,
    fragment_programs: [*mut sys::FragmentProgram; Blend::ALL.len()],
    screen: *mut sys::RenderTarget,
    buffers: [FrameBuffer; FRAME_BUFFERS],
    no_depth: sys::DepthStencilSurface,
    /// The buffer being drawn.
    back: usize,
    /// One word a frame in flight, written by the GPU.
    done: *mut u32,
}

extern "C" fn show_frame(data: *const c_void) {
    // SAFETY: the queue passes a copy of the `Shown` given to it.
    let shown = unsafe { &*data.cast::<Shown>() };
    let frame = sys::DisplayFrame::whole_screen(shown.base);
    // SAFETY: the buffer lives as long as the context; the wait keeps the
    // buffer it replaces from being drawn into while still on screen.
    unsafe {
        sys::sceDisplaySetFrameBuf(&frame, sys::DISPLAY_AT_NEXT_VBLANK);
        sys::sceDisplayWaitVblankStart();
    }
}

extern "C" fn patcher_alloc(_: *mut c_void, size: u32) -> *mut c_void {
    // SAFETY: the C allocator, for the system library's own records.
    unsafe { sys::malloc(size as usize) }
}

extern "C" fn patcher_free(_: *mut c_void, memory: *mut c_void) {
    // SAFETY: `memory` came from `patcher_alloc`.
    unsafe { sys::free(memory) }
}

fn color_surface(size: UVec2, stride: u32, data: *mut c_void) -> Result<sys::ColorSurface> {
    let mut surface = sys::ColorSurface::EMPTY;
    // SAFETY: `data` holds `stride * size.y` texels of four bytes. The zeros
    // are a linear layout, no downscale and a 32-bit output register.
    check("sceGxmColorSurfaceInit", unsafe {
        sys::sceGxmColorSurfaceInit(
            &mut surface,
            sys::COLOR_FORMAT_A8B8G8R8,
            0,
            0,
            0,
            size.x,
            size.y,
            stride,
            data,
        )
    })?;
    Ok(surface)
}

fn render_target(size: UVec2) -> Result<*mut sys::RenderTarget> {
    const NO_MEMORY_GIVEN: sys::Uid = -1;
    let params = sys::RenderTargetParams {
        flags: 0,
        width: size.x as u16,
        height: size.y as u16,
        scenes_per_frame: 1,
        multisample_mode: 0,
        multisample_locations: 0,
        driver_memory: NO_MEMORY_GIVEN,
    };
    let mut target = std::ptr::null_mut();
    // SAFETY: `params` is whole; the call writes one pointer.
    check("sceGxmCreateRenderTarget", unsafe {
        sys::sceGxmCreateRenderTarget(&params, &mut target)
    })?;
    Ok(target)
}

impl Gxm {
    /// Take over the GPU and the screen. Once a process: GXM stays initialized
    /// until the program ends.
    pub(crate) fn new() -> Result<Self> {
        // SAFETY throughout: every structure is laid out as the headers have
        // it (`sys` asserts the sizes) and every block passed is leaked.
        let params = sys::InitializeParams {
            flags: 0,
            display_queue_max_pending: FRAME_BUFFERS as u32 - 1,
            display_queue_callback: show_frame,
            display_queue_data_size: size_of::<Shown>() as u32,
            parameter_buffer_size: sys::PARAMETER_BUFFER_BYTES,
        };
        check("sceGxmInitialize", unsafe {
            sys::sceGxmInitialize(&params)
        })?;

        let ring = |size| Ok::<_, anyhow::Error>(GpuMemory::new(Place::Main, size)?.leak());
        let (usse, usse_offset) = shader_memory(
            sys::FRAGMENT_USSE_RING_BYTES,
            "sceGxmMapFragmentUsseMemory",
            sys::sceGxmMapFragmentUsseMemory,
        )?;
        let host = Box::leak(vec![0u64; sys::CONTEXT_HOST_BYTES / 8].into_boxed_slice());
        let params = sys::ContextParams {
            host: host.as_mut_ptr().cast(),
            host_size: sys::CONTEXT_HOST_BYTES as u32,
            vdm_ring: ring(sys::VDM_RING_BYTES)?,
            vdm_ring_size: sys::VDM_RING_BYTES as u32,
            vertex_ring: ring(sys::VERTEX_RING_BYTES)?,
            vertex_ring_size: sys::VERTEX_RING_BYTES as u32,
            fragment_ring: ring(sys::FRAGMENT_RING_BYTES)?,
            fragment_ring_size: sys::FRAGMENT_RING_BYTES as u32,
            fragment_usse_ring: usse,
            fragment_usse_ring_size: sys::FRAGMENT_USSE_RING_BYTES as u32,
            fragment_usse_offset: usse_offset,
        };
        let mut context = std::ptr::null_mut();
        check("sceGxmCreateContext", unsafe {
            sys::sceGxmCreateContext(&params, &mut context)
        })?;
        // From here on an error destroys it.
        let context = Context(context);

        let (vertex_program, fragment_programs) = programs()?;
        let frame_buffer = || -> Result<FrameBuffer> {
            let base = GpuMemory::new(Place::Video, SCREEN_BYTES)?.leak();
            let size = UVec2::new(sys::SCREEN_WIDTH, sys::SCREEN_HEIGHT);
            let surface = color_surface(size, sys::SCREEN_WIDTH, base)?;
            let mut sync = std::ptr::null_mut();
            check("sceGxmSyncObjectCreate", unsafe {
                sys::sceGxmSyncObjectCreate(&mut sync)
            })?;
            Ok(FrameBuffer {
                base,
                surface,
                sync,
            })
        };
        let mut no_depth = sys::DepthStencilSurface::EMPTY;
        check("sceGxmDepthStencilSurfaceInitDisabled", unsafe {
            sys::sceGxmDepthStencilSurfaceInitDisabled(&mut no_depth)
        })?;
        let done = unsafe { sys::sceGxmGetNotificationRegion() };
        for slot in 0..FRAMES_IN_FLIGHT {
            unsafe { done.add(slot).write_volatile(0) };
        }
        Ok(Self {
            context,
            vertex_program,
            fragment_programs,
            screen: render_target(UVec2::new(sys::SCREEN_WIDTH, sys::SCREEN_HEIGHT))?,
            buffers: [frame_buffer()?, frame_buffer()?, frame_buffer()?],
            no_depth,
            back: 0,
            done,
        })
    }

    /// Start drawing into `target`, or into the frame to be shown. Until
    /// something covers it, a target keeps what it held.
    pub(crate) fn begin(&self, target: Option<&Target>) -> Result<()> {
        let back = &self.buffers[self.back];
        let (size, render_target, surface, sync) = match target {
            Some(target) => (
                target.size,
                target.target,
                &target.surface,
                std::ptr::null_mut(),
            ),
            None => (
                UVec2::new(sys::SCREEN_WIDTH, sys::SCREEN_HEIGHT),
                self.screen,
                &back.surface,
                back.sync,
            ),
        };
        // SAFETY: the target, surface and sync object belong together and
        // outlive the scene.
        check("sceGxmBeginScene", unsafe {
            sys::sceGxmBeginScene(
                self.context.0,
                0,
                render_target,
                std::ptr::null(),
                std::ptr::null_mut(),
                sync,
                surface,
                &self.no_depth,
            )
        })?;
        let half = size.as_vec2() / 2.0;
        const HALF_DEPTH: f32 = 0.5;
        const CULL_NONE: u32 = 0;
        // SAFETY: between begin and end, on the context's one thread.
        unsafe {
            sys::sceGxmSetViewport(
                self.context.0,
                half.x,
                half.x,
                half.y,
                -half.y,
                HALF_DEPTH,
                HALF_DEPTH,
            );
            sys::sceGxmSetFrontDepthFunc(self.context.0, sys::DEPTH_FUNC_ALWAYS);
            sys::sceGxmSetFrontDepthWriteEnable(self.context.0, sys::DEPTH_WRITE_DISABLED);
            sys::sceGxmSetCullMode(self.context.0, CULL_NONE);
            sys::sceGxmSetVertexProgram(self.context.0, self.vertex_program);
        }
        Ok(())
    }

    /// Draw triangles. `vertices` and `indices` point into mapped memory
    /// that is left alone until the frame is drawn.
    pub(crate) fn draw(
        &self,
        blend: Blend,
        texture: &sys::Texture,
        vertices: *const c_void,
        indices: *const c_void,
        count: usize,
    ) -> Result<()> {
        const TRIANGLES: u32 = 0;
        const INDICES_16_BIT: u32 = 0;
        // SAFETY: the caller's promise above; the texture words are copied.
        unsafe {
            sys::sceGxmSetFragmentProgram(self.context.0, self.fragment_programs[blend as usize]);
            check(
                "sceGxmSetFragmentTexture",
                sys::sceGxmSetFragmentTexture(self.context.0, 0, texture),
            )?;
            check(
                "sceGxmSetVertexStream",
                sys::sceGxmSetVertexStream(self.context.0, 0, vertices),
            )?;
            check(
                "sceGxmDraw",
                sys::sceGxmDraw(
                    self.context.0,
                    TRIANGLES,
                    INDICES_16_BIT,
                    indices,
                    count as u32,
                ),
            )?;
        }
        Ok(())
    }

    /// End a scene. `last_of` is the frame it is the last scene of, if it is.
    pub(crate) fn end(&self, last_of: Option<u32>) -> Result<()> {
        let done = last_of.map(|frame| self.notification(frame));
        // SAFETY: the notification is copied; its word is the driver's.
        check("sceGxmEndScene", unsafe {
            sys::sceGxmEndScene(
                self.context.0,
                std::ptr::null(),
                done.as_ref().map_or(std::ptr::null(), std::ptr::from_ref),
            )
        })?;
        Ok(())
    }

    fn notification(&self, frame: u32) -> sys::Notification {
        sys::Notification {
            // SAFETY: the region has far more words than frames in flight.
            address: unsafe { self.done.add(frame as usize % FRAMES_IN_FLIGHT) },
            value: frame,
        }
    }

    /// Wait until the GPU has drawn `frame`, which is one of the last
    /// `FRAMES_IN_FLIGHT` ended.
    pub(crate) fn wait_for(&self, frame: u32) -> Result<()> {
        // SAFETY: waits on a word the GPU writes when the frame is done.
        check("sceGxmNotificationWait", unsafe {
            sys::sceGxmNotificationWait(&self.notification(frame))
        })?;
        Ok(())
    }

    /// The last frame the GPU has finished, or 0 before the first.
    pub(crate) fn drawn_through(&self) -> u32 {
        (0..FRAMES_IN_FLIGHT)
            // SAFETY: the GPU writes these words; they are read whole.
            .map(|slot| unsafe { self.done.add(slot).read_volatile() })
            .max()
            .unwrap_or(0)
    }

    /// Wait until the GPU has nothing left to do.
    pub(crate) fn wait_idle(&self) {
        // SAFETY: outside a scene.
        unsafe { sys::sceGxmFinish(self.context.0) };
    }

    /// Queue the drawn frame for the screen, waiting while the queue is full.
    pub(crate) fn show(&mut self) -> Result<()> {
        let next = &self.buffers[self.back];
        let front = &self.buffers[(self.back + FRAME_BUFFERS - 1) % FRAME_BUFFERS];
        let shown = Shown { base: next.base };
        // SAFETY: the queue copies `shown`; the sync objects live on.
        check("sceGxmDisplayQueueAddEntry", unsafe {
            sys::sceGxmDisplayQueueAddEntry(
                front.sync,
                next.sync,
                std::ptr::from_ref(&shown).cast(),
            )
        })?;
        self.back = (self.back + 1) % FRAME_BUFFERS;
        Ok(())
    }
}

type MapShaderMemory = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;

/// Memory for shader code, mapped by `map` for good, and the offset the GPU
/// knows it by. `size` is a multiple of 4 KiB.
fn shader_memory(size: usize, call: &str, map: MapShaderMemory) -> Result<(*mut c_void, u32)> {
    let memory = GpuMemory::unmapped(Place::Main, size)?;
    let mut offset = 0;
    // SAFETY: the block is that size; the call writes one integer.
    check(call, unsafe {
        map(memory.base(), memory.size() as u32, &mut offset)
    })?;
    Ok((memory.leak(), offset))
}

type Programs = (
    *mut sys::VertexProgram,
    [*mut sys::FragmentProgram; Blend::ALL.len()],
);

/// Patch the shader pair for the vertex layout and every blend mode.
fn programs() -> Result<Programs> {
    let buffer = GpuMemory::new(Place::Main, PATCHER_BYTES)?.leak();
    let (vertex_usse, vertex_offset) = shader_memory(
        PATCHER_BYTES,
        "sceGxmMapVertexUsseMemory",
        sys::sceGxmMapVertexUsseMemory,
    )?;
    let (fragment_usse, fragment_offset) = shader_memory(
        PATCHER_BYTES,
        "sceGxmMapFragmentUsseMemory",
        sys::sceGxmMapFragmentUsseMemory,
    )?;
    let none = std::ptr::null();
    let params = sys::ShaderPatcherParams {
        user_data: std::ptr::null_mut(),
        host_alloc: patcher_alloc,
        host_free: patcher_free,
        buffer_alloc: none,
        buffer_free: none,
        buffer,
        buffer_size: PATCHER_BYTES as u32,
        vertex_usse_alloc: none,
        vertex_usse_free: none,
        vertex_usse,
        vertex_usse_size: PATCHER_BYTES as u32,
        vertex_usse_offset: vertex_offset,
        fragment_usse_alloc: none,
        fragment_usse_free: none,
        fragment_usse,
        fragment_usse_size: PATCHER_BYTES as u32,
        fragment_usse_offset: fragment_offset,
    };
    let mut patcher = std::ptr::null_mut();
    // SAFETY: `params` is whole and its blocks are never freed.
    check("sceGxmShaderPatcherCreate", unsafe {
        sys::sceGxmShaderPatcherCreate(&params, &mut patcher)
    })?;

    let register = |program: gxp::Program| -> Result<(*const c_void, *mut sys::ShaderPatcherId)> {
        // The patcher keeps the pointer, so the program stays for good.
        let program: *const c_void = Box::leak(program).as_ptr().cast();
        let mut id = std::ptr::null_mut();
        // SAFETY: a whole program (`gxp`'s tests), never freed.
        unsafe {
            check("sceGxmProgramCheck", sys::sceGxmProgramCheck(program))?;
            check(
                "sceGxmShaderPatcherRegisterProgram",
                sys::sceGxmShaderPatcherRegisterProgram(patcher, program, &mut id),
            )?;
        }
        Ok((program, id))
    };
    let (vertex_code, vertex_id) = register(gxp::vertex_program())?;
    let (_, fragment_id) = register(gxp::fragment_program())?;

    let attribute = |offset: usize, components, register| sys::VertexAttribute {
        stream: 0,
        offset: offset as u16,
        format: sys::ATTRIBUTE_F32,
        components,
        register,
    };
    let attributes = [
        attribute(offset_of!(Vertex, position), 4, gxp::POSITION_REGISTER),
        attribute(offset_of!(Vertex, multiply), 4, gxp::MULTIPLY_REGISTER),
        attribute(offset_of!(Vertex, add), 4, gxp::ADD_REGISTER),
        attribute(offset_of!(Vertex, uv), 2, gxp::UV_REGISTER),
    ];
    const BY_16_BIT_INDEX: u16 = 0;
    let stream = sys::VertexStream {
        stride: size_of::<Vertex>() as u16,
        index_source: BY_16_BIT_INDEX,
    };
    let mut vertex_program = std::ptr::null_mut();
    // SAFETY: the counts match the arrays, which the call copies.
    check("sceGxmShaderPatcherCreateVertexProgram", unsafe {
        sys::sceGxmShaderPatcherCreateVertexProgram(
            patcher,
            vertex_id,
            attributes.as_ptr(),
            attributes.len() as u32,
            &stream,
            1,
            &mut vertex_program,
        )
    })?;
    let mut fragment_programs = [std::ptr::null_mut(); Blend::ALL.len()];
    for blend in Blend::ALL {
        let info = blend.info();
        // SAFETY: `info` lives across the call; the vertex program is the
        // one these are drawn with.
        check("sceGxmShaderPatcherCreateFragmentProgram", unsafe {
            sys::sceGxmShaderPatcherCreateFragmentProgram(
                patcher,
                fragment_id,
                sys::OUTPUT_UCHAR4,
                0,
                info.as_ref().map_or(std::ptr::null(), std::ptr::from_ref),
                vertex_code,
                &mut fragment_programs[blend as usize],
            )
        })?;
    }
    Ok((vertex_program, fragment_programs))
}
