//! GPU fences that tell engine-core which submissions are finished (ADR 0071).
//!
//! After each frame's last call the renderer inserts a fence tagged with the
//! frame's submission serial, and later asks, without waiting, whether it has
//! signalled. When it has, every submission up to its serial is finished, so
//! engine-core may write into the textures they sampled without the driver
//! copying them.
//!
//! The fence comes from GL sync objects where the context has them (GL 3.2,
//! `GL_ARB_sync`, GLES 3.0), else from the host (`HostFences`, which native
//! hosts implement with `EGL_KHR_fence_sync` for GLES 2 contexts), else there
//! is none: then nothing is ever reported finished, and engine-core keeps
//! drawn textures as they are.
//!
//! At most `MOST_PENDING_FENCES` wait at once. While that many are pending
//! no new one is made; the next fence made covers the frames in between, as
//! a fence signals only once everything submitted before it has finished.
//! A fence that can't be made or queried reports nothing.

use std::collections::VecDeque;

use glow::HasContext;

/// Fences waiting to signal at once. A GPU rarely runs more than three
/// frames behind; one more lets a frame start while the oldest is signalling.
const MOST_PENDING_FENCES: usize = 4;

/// Fences a host makes in its own API, for contexts without GL sync objects.
/// Handles are the host's own.
pub trait HostFences {
    /// A fence after every call made so far in the current context; `None`
    /// when it couldn't be made.
    fn insert(&mut self) -> Option<u64>;
    /// Whether the fence has signalled, without waiting; `None` when the
    /// query failed.
    fn is_signalled(&mut self, fence: u64) -> Option<bool>;
    fn delete(&mut self, fence: u64);
}

enum Source {
    None,
    GlSync,
    Host(Box<dyn HostFences>),
}

enum Fence {
    Gl(glow::NativeFence),
    Host(u64),
}

pub(crate) struct GpuFences {
    source: Source,
    /// Fences and the serial of the submission each follows, oldest first.
    pending: VecDeque<(u64, Fence)>,
}

impl GpuFences {
    /// Fences from GL sync objects when the context has them.
    pub(crate) fn new(gl: &glow::Context) -> Self {
        let source = if has_gl_sync(gl) {
            Source::GlSync
        } else {
            Source::None
        };
        Self {
            source,
            pending: VecDeque::with_capacity(MOST_PENDING_FENCES),
        }
    }

    /// Use the host's fences, when the context has no GL sync objects.
    pub(crate) fn offer_host_fences(&mut self, fences: Box<dyn HostFences>) {
        if matches!(self.source, Source::None) {
            self.source = Source::Host(fences);
        }
    }

    pub(crate) fn has_fences(&self) -> bool {
        !matches!(self.source, Source::None)
    }

    /// A fence after submission `serial`, unless enough are pending.
    pub(crate) fn insert_after(&mut self, gl: &glow::Context, serial: u64) {
        if self.pending.len() >= MOST_PENDING_FENCES {
            return;
        }
        let fence = match &mut self.source {
            Source::None => return,
            Source::GlSync => match unsafe { gl.fence_sync(glow::SYNC_GPU_COMMANDS_COMPLETE, 0) } {
                Ok(fence) => Fence::Gl(fence),
                Err(_) => return,
            },
            Source::Host(host) => match host.insert() {
                Some(fence) => Fence::Host(fence),
                None => return,
            },
        };
        self.pending.push_back((serial, fence));
    }

    /// The newest serial whose fence has signalled since the last call, if
    /// any. Fences signal in order, so this stops at the first that hasn't.
    pub(crate) fn poll(&mut self, gl: &glow::Context) -> Option<u64> {
        let mut finished = None;
        while let Some((serial, fence)) = self.pending.front() {
            let signalled = match (fence, &mut self.source) {
                (Fence::Gl(fence), Source::GlSync) => {
                    Some(unsafe { gl.get_sync_status(*fence) } == glow::SIGNALED)
                }
                (Fence::Host(fence), Source::Host(host)) => host.is_signalled(*fence),
                _ => None,
            };
            if signalled != Some(true) {
                break;
            }
            finished = Some(*serial);
            let (_, fence) = self.pending.pop_front().expect("the front was just read");
            self.delete(gl, fence);
        }
        finished
    }

    /// Delete every pending fence, with the context current.
    pub(crate) fn delete_all(&mut self, gl: &glow::Context) {
        while let Some((_, fence)) = self.pending.pop_front() {
            self.delete(gl, fence);
        }
    }

    fn delete(&mut self, gl: &glow::Context, fence: Fence) {
        match (fence, &mut self.source) {
            (Fence::Gl(fence), _) => unsafe { gl.delete_sync(fence) },
            (Fence::Host(fence), Source::Host(host)) => host.delete(fence),
            (Fence::Host(_), _) => {}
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
