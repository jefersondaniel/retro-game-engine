//! GPU fences that tell engine-core which submissions are finished (ADR 0071).
//!
//! After each frame's last call the renderer inserts a fence tagged with the
//! frame's submission serial, and later asks, without waiting, whether it has
//! signalled. When it has, every submission up to its serial is finished, so
//! engine-core may write into the textures they sampled without the driver
//! copying them.
//!
//! Fences are GL sync objects, which GL 3.2, `GL_ARB_sync` and GLES 3.0
//! have. A GLES 2 context has none, and nothing is reported finished: then
//! engine-core keeps drawn textures as they are. `EGL_KHR_fence_sync` could
//! serve GLES 2, but on a Mali-450 a fence each frame made every frame about
//! 4 ms slower, so it isn't used.
//!
//! At most `MOST_PENDING_FENCES` wait at once. While that many are pending
//! no new one is made; the next fence made covers the frames in between, as
//! a fence signals only once everything submitted before it has finished.
//! A fence that can't be made reports nothing.

use std::collections::VecDeque;

use glow::HasContext;

/// Fences waiting to signal at once. A GPU rarely runs more than three
/// frames behind; one more lets a frame start while the oldest is signalling.
const MOST_PENDING_FENCES: usize = 4;

pub(crate) struct GpuFences {
    /// Whether the context has GL sync objects.
    available: bool,
    /// Fences and the serial of the submission each follows, oldest first.
    pending: VecDeque<(u64, glow::NativeFence)>,
}

impl GpuFences {
    pub(crate) fn new(gl: &glow::Context) -> Self {
        Self {
            available: has_gl_sync(gl),
            pending: VecDeque::with_capacity(MOST_PENDING_FENCES),
        }
    }

    /// A fence after submission `serial`, unless enough are pending.
    pub(crate) fn insert_after(&mut self, gl: &glow::Context, serial: u64) {
        if !self.available || self.pending.len() >= MOST_PENDING_FENCES {
            return;
        }
        if let Ok(fence) = unsafe { gl.fence_sync(glow::SYNC_GPU_COMMANDS_COMPLETE, 0) } {
            self.pending.push_back((serial, fence));
        }
    }

    /// The newest serial whose fence has signalled since the last call, if
    /// any. Fences signal in order, so this stops at the first that hasn't.
    pub(crate) fn poll(&mut self, gl: &glow::Context) -> Option<u64> {
        let mut finished = None;
        while let Some(&(serial, fence)) = self.pending.front() {
            if unsafe { gl.get_sync_status(fence) } != glow::SIGNALED {
                break;
            }
            finished = Some(serial);
            self.pending.pop_front();
            unsafe { gl.delete_sync(fence) };
        }
        finished
    }

    /// Delete every pending fence, with the context current.
    pub(crate) fn delete_all(&mut self, gl: &glow::Context) {
        while let Some((_, fence)) = self.pending.pop_front() {
            unsafe { gl.delete_sync(fence) };
        }
    }
}

/// Whether the context has GL sync objects: core in GL 3.2 and GLES 3.0,
/// and `GL_ARB_sync` adds them to older desktop contexts under the same
/// names.
fn has_gl_sync(gl: &glow::Context) -> bool {
    let version = gl.version();
    let core = if version.is_embedded {
        version.major >= 3
    } else {
        (version.major, version.minor) >= (3, 2)
    };
    core || (!version.is_embedded && gl.supported_extensions().contains("GL_ARB_sync"))
}
