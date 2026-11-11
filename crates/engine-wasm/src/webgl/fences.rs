//! WebGL 2 fences that tell engine-core which submissions are finished
//! (ADR 0071).
//!
//! After each frame the renderer makes a fence tagged with the frame's
//! submission serial, and at the start of later ticks asks, without waiting,
//! whether it has signalled. WebGL 2 changes a fence's status only between
//! tasks of the browser's event loop, so a fence made in one animation frame
//! is first seen signalled in a later one. A WebGL 1 context has no fences:
//! then nothing is reported finished, and engine-core keeps drawn textures as
//! they are.
//!
//! At most `MOST_PENDING_FENCES` wait at once; the next fence made covers
//! the frames in between.

use std::collections::VecDeque;

use web_sys::{WebGl2RenderingContext, WebGlSync};

/// Fences waiting to signal at once. A GPU rarely runs more than three
/// frames behind; one more lets a frame start while the oldest is signalling.
const MOST_PENDING_FENCES: usize = 4;

pub(super) struct WebGlFences {
    /// The context as WebGL 2, when the browser gave one.
    gl2: Option<WebGl2RenderingContext>,
    /// Fences and the serial of the submission each follows, oldest first.
    pending: VecDeque<(u64, WebGlSync)>,
}

impl WebGlFences {
    pub(super) fn new(gl2: Option<WebGl2RenderingContext>) -> Self {
        Self {
            gl2,
            pending: VecDeque::with_capacity(MOST_PENDING_FENCES),
        }
    }

    /// A fence after submission `serial`, unless enough are pending.
    pub(super) fn insert_after(&mut self, serial: u64) {
        let Some(gl2) = &self.gl2 else {
            return;
        };
        if self.pending.len() >= MOST_PENDING_FENCES {
            return;
        }
        if let Some(fence) = gl2.fence_sync(WebGl2RenderingContext::SYNC_GPU_COMMANDS_COMPLETE, 0) {
            self.pending.push_back((serial, fence));
        }
    }

    /// The newest serial whose fence has signalled since the last call, if
    /// any. Fences signal in order, so this stops at the first that hasn't.
    pub(super) fn poll(&mut self) -> Option<u64> {
        let gl2 = self.gl2.as_ref()?;
        let mut finished = None;
        while let Some((serial, fence)) = self.pending.front() {
            let status = gl2.get_sync_parameter(fence, WebGl2RenderingContext::SYNC_STATUS);
            if status.as_f64() != Some(f64::from(WebGl2RenderingContext::SIGNALED)) {
                break;
            }
            finished = Some(*serial);
            let (_, fence) = self.pending.pop_front().expect("the front was just read");
            gl2.delete_sync(Some(&fence));
        }
        finished
    }

    /// Forget pending fences: the context was lost, or its objects are all
    /// being made again.
    pub(super) fn forget_all(&mut self) {
        self.pending.clear();
    }
}
