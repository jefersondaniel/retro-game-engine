//! WebGL 2 fences that tell engine-core which submissions are finished
//! (ADR 0071), made only where their answer can matter (ADR 0088).
//!
//! What a fence finds out is read only when the renderer places texels into
//! a page: an image offered to an atlas, a palette row, a glyph. A call into
//! WebGL costs about a tenth of a millisecond on the slowest browsers, so a
//! fence each frame and the polls that follow it cost a frame up to half a
//! millisecond even while nothing is placed. So after a submission:
//!
//! - when its frame placed texels (`host::texture_page_placements` grew),
//!   a fence follows it, as one followed every submission before, so the
//!   placements that tend to come next learn that it, and everything before
//!   it, finished as soon as they did then;
//! - otherwise a fence follows only every `QUIET_FENCE_INTERVAL`th one, so
//!   the first placement after a quiet spell sees completion at most that
//!   many frames, less one, later than a fence each frame would show it.
//!
//! A fence signals only once everything submitted before it has finished, so
//! the next fence made covers the submissions in between: skipping fences
//! makes completion known later, never earlier. Pending fences are polled at
//! the start of every tick, oldest first, until one hasn't signalled; with no
//! fence pending nothing is called. So a steady run of frames that place
//! nothing makes one fence, one to three polls and one delete per interval.
//!
//! WebGL 2 changes a fence's status only between tasks of the browser's event
//! loop, so a fence made in one animation frame is first seen signalled in a
//! later one. A WebGL 1 context has no fences: then nothing is called,
//! nothing is reported finished, and engine-core keeps drawn textures busy.
//!
//! At most `MOST_PENDING_FENCES` wait at once; a fence due while that many
//! are pending stays due until one can be made. `Fences` is generic over the
//! calls it makes (`FenceCalls`), so tests drive it with a fake GPU.

use std::collections::VecDeque;

use web_sys::{WebGl2RenderingContext, WebGlSync};

/// Fences waiting to signal at once. A GPU rarely runs more than three
/// frames behind; one more lets a frame start while the oldest is signalling.
const MOST_PENDING_FENCES: usize = 4;

/// Submissions per fence while no frame places texels. A placement after a
/// quiet spell sees completion at most this many frames, less one, late (a
/// quarter of a second at 60 frames a second), and steady frames pay for a
/// fence, its polls and its delete once in this many: about a quarter of a
/// call a frame instead of about four.
const QUIET_FENCE_INTERVAL: u32 = 16;

/// The WebGL 2 calls fences make, so tests can stand in for the GPU.
pub(super) trait FenceCalls {
    type Fence;
    /// `fenceSync`, after every command submitted so far; `None` when the
    /// browser made none (a lost context).
    fn make_fence(&self) -> Option<Self::Fence>;
    /// `getSyncParameter(SYNC_STATUS)`, without waiting.
    fn has_signalled(&self, fence: &Self::Fence) -> bool;
    /// `deleteSync`.
    fn delete_fence(&self, fence: Self::Fence);
}

impl FenceCalls for WebGl2RenderingContext {
    type Fence = WebGlSync;

    fn make_fence(&self) -> Option<WebGlSync> {
        self.fence_sync(WebGl2RenderingContext::SYNC_GPU_COMMANDS_COMPLETE, 0)
    }

    fn has_signalled(&self, fence: &WebGlSync) -> bool {
        let status = self.get_sync_parameter(fence, WebGl2RenderingContext::SYNC_STATUS);
        status.as_f64() == Some(f64::from(WebGl2RenderingContext::SIGNALED))
    }

    fn delete_fence(&self, fence: WebGlSync) {
        self.delete_sync(Some(&fence));
    }
}

/// The browser host's fences.
pub(super) type WebGlFences = Fences<WebGl2RenderingContext>;

pub(super) struct Fences<Calls: FenceCalls> {
    /// The context as WebGL 2, when the browser gave one.
    calls: Option<Calls>,
    /// Fences and the serial of the submission each follows, oldest first.
    pending: VecDeque<PendingFence<Calls::Fence>>,
    schedule: FenceSchedule,
}

struct PendingFence<Fence> {
    serial: u64,
    fence: Fence,
}

impl<Calls: FenceCalls> Fences<Calls> {
    pub(super) fn new(calls: Option<Calls>) -> Self {
        Self {
            calls,
            pending: VecDeque::with_capacity(MOST_PENDING_FENCES),
            schedule: FenceSchedule::new(),
        }
    }

    /// Note submission `serial`, made when engine-core had counted
    /// `page_placements` placements (`host::texture_page_placements`), and
    /// fence it when a fence is due and fewer than `MOST_PENDING_FENCES`
    /// wait.
    pub(super) fn after_submission(&mut self, serial: u64, page_placements: u64) {
        let Some(calls) = &self.calls else {
            return;
        };
        if !self.schedule.fence_due(page_placements) || self.pending.len() >= MOST_PENDING_FENCES {
            return;
        }
        if let Some(fence) = calls.make_fence() {
            self.pending.push_back(PendingFence { serial, fence });
            self.schedule.fenced();
        }
    }

    /// The newest serial whose fence has signalled since the last call, if
    /// any. Fences signal in order, so this stops at the first that hasn't.
    pub(super) fn poll(&mut self) -> Option<u64> {
        let calls = self.calls.as_ref()?;
        let mut finished = None;
        while let Some(oldest) = self.pending.front() {
            if !calls.has_signalled(&oldest.fence) {
                break;
            }
            let oldest = self.pending.pop_front().expect("the front was just read");
            finished = Some(oldest.serial);
            calls.delete_fence(oldest.fence);
        }
        finished
    }

    /// Forget pending fences without a call: the context was lost, or its
    /// objects are all being made again. The next submission is fenced.
    pub(super) fn forget_all(&mut self) {
        self.pending.clear();
        self.schedule.restart();
    }
}

/// When a submission gets a fence (see the module comment).
struct FenceSchedule {
    /// Submissions noted since the last fence was made.
    unfenced_submissions: u32,
    /// The placement count at the last submission noted.
    seen_placements: Option<u64>,
    /// A frame placed texels since the last fence was made.
    placed_since_fence: bool,
}

impl FenceSchedule {
    /// Due at the first submission, so completion is known from the start.
    fn new() -> Self {
        Self {
            unfenced_submissions: QUIET_FENCE_INTERVAL - 1,
            seen_placements: None,
            placed_since_fence: false,
        }
    }

    /// Note a submission made at `page_placements`, and say whether a fence
    /// should follow it. One stays due until `fenced`.
    fn fence_due(&mut self, page_placements: u64) -> bool {
        self.unfenced_submissions = self.unfenced_submissions.saturating_add(1);
        if self
            .seen_placements
            .is_some_and(|seen| seen != page_placements)
        {
            self.placed_since_fence = true;
        }
        self.seen_placements = Some(page_placements);
        self.placed_since_fence || self.unfenced_submissions >= QUIET_FENCE_INTERVAL
    }

    fn fenced(&mut self) {
        self.unfenced_submissions = 0;
        self.placed_since_fence = false;
    }

    /// A new context: its first submission is fenced.
    fn restart(&mut self) {
        *self = Self {
            seen_placements: self.seen_placements,
            ..Self::new()
        };
    }
}

#[cfg(test)]
mod tests;
