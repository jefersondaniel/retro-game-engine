//! Bounded lifecycle state for asynchronous WebAudio resident decodes.
//!
//! `decodeAudioData` has no abort API, so cancellation is logical: queued tasks
//! check before invoking the browser, started tasks keep their job/byte charge
//! until settlement, and canceled results are dropped before entering the
//! bounded completion queue. Browser-specific decode calls stay in `audio.rs`;
//! this module provides the deterministic state/future seam used by tests.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::rc::Rc;

pub(super) enum DecodeCompletion<T> {
    Ready { sound_id: u64, value: T },
    Failed { sound_id: u64, error: String },
    Cancelled { sound_id: u64 },
}

impl<T> DecodeCompletion<T> {
    pub(super) fn sound_id(&self) -> u64 {
        match self {
            Self::Ready { sound_id, .. }
            | Self::Failed { sound_id, .. }
            | Self::Cancelled { sound_id } => *sound_id,
        }
    }
}

struct DecodeJob {
    encoded_bytes: usize,
    cancelled: Rc<Cell<bool>>,
    started: bool,
    completed: bool,
}

pub(super) struct PendingDecodeJobs<T> {
    jobs: HashMap<u64, DecodeJob>,
    encoded_bytes: usize,
    completions: VecDeque<DecodeCompletion<T>>,
    max_jobs: usize,
    max_encoded_bytes: usize,
    #[cfg(test)]
    actual_starts: usize,
    #[cfg(test)]
    job_high_water: usize,
    #[cfg(test)]
    byte_high_water: usize,
    #[cfg(test)]
    completion_high_water: usize,
}

impl<T> PendingDecodeJobs<T> {
    pub(super) fn new(max_jobs: usize, max_encoded_bytes: usize) -> Self {
        assert!(max_jobs > 0, "WebAudio decode job cap must be non-zero");
        Self {
            jobs: HashMap::with_capacity(max_jobs),
            encoded_bytes: 0,
            completions: VecDeque::with_capacity(max_jobs),
            max_jobs,
            max_encoded_bytes,
            #[cfg(test)]
            actual_starts: 0,
            #[cfg(test)]
            job_high_water: 0,
            #[cfg(test)]
            byte_high_water: 0,
            #[cfg(test)]
            completion_high_water: 0,
        }
    }

    pub(super) fn reserve(&mut self, sound_id: u64, encoded_bytes: usize) -> Result<(), String> {
        if self.jobs.contains_key(&sound_id) {
            return Err(format!(
                "WebAudio decode job already exists for sound #{sound_id}"
            ));
        }
        if self.jobs.len() >= self.max_jobs {
            return Err(format!(
                "WebAudio resident decode queue is full; max in-flight jobs: {}",
                self.max_jobs
            ));
        }
        let total = super::checked_resource_total(
            self.encoded_bytes,
            encoded_bytes,
            self.max_encoded_bytes,
            "WebAudio in-flight encoded decode bytes",
        )?;
        self.jobs.insert(
            sound_id,
            DecodeJob {
                encoded_bytes,
                cancelled: Rc::new(Cell::new(false)),
                started: false,
                completed: false,
            },
        );
        self.encoded_bytes = total;
        #[cfg(test)]
        {
            self.job_high_water = self.job_high_water.max(self.jobs.len());
            self.byte_high_water = self.byte_high_water.max(self.encoded_bytes);
        }
        Ok(())
    }

    pub(super) fn cancel(&mut self, sound_id: u64) -> bool {
        let Some(job) = self.jobs.get(&sound_id) else {
            return false;
        };
        job.cancelled.set(true);
        if job.completed {
            if let Some(completion) = self
                .completions
                .iter_mut()
                .find(|completion| completion.sound_id() == sound_id)
            {
                *completion = DecodeCompletion::Cancelled { sound_id };
            }
        }
        true
    }

    fn begin(&mut self, sound_id: u64) -> bool {
        let Some(job) = self.jobs.get_mut(&sound_id) else {
            return false;
        };
        if job.started || job.completed {
            return false;
        }
        if job.cancelled.get() {
            self.complete(sound_id, DecodeCompletion::Cancelled { sound_id });
            return false;
        }
        job.started = true;
        #[cfg(test)]
        {
            self.actual_starts += 1;
        }
        true
    }

    fn finish(&mut self, sound_id: u64, result: Result<T, String>) {
        let Some(job) = self.jobs.get(&sound_id) else {
            return;
        };
        if job.completed {
            return;
        }
        let completion = if job.cancelled.get() {
            drop(result);
            DecodeCompletion::Cancelled { sound_id }
        } else {
            match result {
                Ok(value) => DecodeCompletion::Ready { sound_id, value },
                Err(error) => DecodeCompletion::Failed { sound_id, error },
            }
        };
        self.complete(sound_id, completion);
    }

    fn complete(&mut self, sound_id: u64, completion: DecodeCompletion<T>) {
        let Some(job) = self.jobs.get_mut(&sound_id) else {
            return;
        };
        if job.completed {
            return;
        }
        assert!(
            self.completions.len() < self.max_jobs,
            "WebAudio decode completion bound invariant violated"
        );
        self.encoded_bytes = self.encoded_bytes.saturating_sub(job.encoded_bytes);
        job.encoded_bytes = 0;
        job.completed = true;
        self.completions.push_back(completion);
        #[cfg(test)]
        {
            self.completion_high_water = self.completion_high_water.max(self.completions.len());
        }
    }

    pub(super) fn take_completions(&mut self, limit: usize) -> Vec<DecodeCompletion<T>> {
        let count = limit.min(self.completions.len());
        let mut drained = Vec::with_capacity(count);
        for _ in 0..count {
            let completion = self
                .completions
                .pop_front()
                .expect("bounded completion count was measured before popping");
            self.jobs.remove(&completion.sound_id());
            drained.push(completion);
        }
        drained
    }
}

pub(super) async fn run_decode_task<T, E, F, Fut>(
    state: Rc<RefCell<PendingDecodeJobs<T>>>,
    sound_id: u64,
    decode: F,
) where
    E: std::fmt::Display,
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<T, E>>,
{
    if !state.borrow_mut().begin(sound_id) {
        return;
    }
    let result = decode().await.map_err(|error| error.to_string());
    state.borrow_mut().finish(sound_id, result);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::future::{ready, Future};
    use std::pin::Pin;
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};

    struct NoopWake;

    impl Wake for NoopWake {
        fn wake(self: Arc<Self>) {}
    }

    fn poll_once(future: Pin<&mut impl Future<Output = ()>>) -> Poll<()> {
        let waker = Waker::from(Arc::new(NoopWake));
        future.poll(&mut Context::from_waker(&waker))
    }

    #[test]
    fn cancellation_before_start_skips_decode_and_holds_quota_until_task_settles() {
        let state = Rc::new(RefCell::new(PendingDecodeJobs::<()>::new(1, 16)));
        state.borrow_mut().reserve(1, 16).unwrap();
        assert!(state.borrow_mut().cancel(1));
        assert!(state.borrow_mut().reserve(2, 1).is_err());
        assert_eq!(state.borrow().encoded_bytes, 16);
        let decode_constructed = Cell::new(false);
        let mut task = Box::pin(run_decode_task(Rc::clone(&state), 1, || {
            decode_constructed.set(true);
            ready(Ok::<_, String>(()))
        }));

        assert!(poll_once(task.as_mut()).is_ready());
        assert!(!decode_constructed.get());
        assert_eq!(state.borrow().actual_starts, 0);
        assert_eq!(state.borrow().encoded_bytes, 0);
        assert_eq!(state.borrow().completions.len(), 1);
    }

    struct ControlledFuture<T> {
        state: Rc<RefCell<ControlledState<T>>>,
    }

    struct ControlledState<T> {
        value: Option<T>,
        polls: usize,
    }

    impl<T> Future for ControlledFuture<T> {
        type Output = Result<T, String>;

        fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
            let mut state = self.state.borrow_mut();
            state.polls += 1;
            match state.value.take() {
                Some(value) => Poll::Ready(Ok(value)),
                None => Poll::Pending,
            }
        }
    }

    struct DropProbe(Rc<Cell<usize>>);

    impl Drop for DropProbe {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn cancellation_after_start_drops_result_before_queueing_small_completion() {
        let state = Rc::new(RefCell::new(PendingDecodeJobs::new(1, 16)));
        state.borrow_mut().reserve(1, 16).unwrap();
        let controlled = Rc::new(RefCell::new(ControlledState {
            value: None,
            polls: 0,
        }));
        let future_state = Rc::clone(&controlled);
        let mut task = Box::pin(run_decode_task(Rc::clone(&state), 1, move || {
            ControlledFuture {
                state: future_state,
            }
        }));

        assert!(poll_once(task.as_mut()).is_pending());
        assert_eq!(state.borrow().actual_starts, 1);
        assert_eq!(state.borrow().encoded_bytes, 16);
        assert!(state.borrow_mut().cancel(1));
        assert!(state.borrow_mut().reserve(2, 1).is_err());

        let drops = Rc::new(Cell::new(0));
        controlled.borrow_mut().value = Some(DropProbe(Rc::clone(&drops)));
        assert!(poll_once(task.as_mut()).is_ready());
        assert_eq!(drops.get(), 1);
        let state = state.borrow();
        assert_eq!(state.encoded_bytes, 0);
        assert_eq!(state.completions.len(), 1);
        assert!(matches!(
            state.completions.front(),
            Some(DecodeCompletion::Cancelled { sound_id: 1 })
        ));
    }

    #[test]
    fn repeated_cancellation_keeps_starts_bytes_and_completions_bounded() {
        const MAX_JOBS: usize = 4;
        const MAX_BYTES: usize = 64;
        let mut state = PendingDecodeJobs::<()>::new(MAX_JOBS, MAX_BYTES);

        for batch in 0..32_u64 {
            for offset in 0..MAX_JOBS as u64 {
                let sound_id = batch * MAX_JOBS as u64 + offset;
                state.reserve(sound_id, MAX_BYTES / MAX_JOBS).unwrap();
            }
            for offset in 0..MAX_JOBS as u64 {
                let sound_id = batch * MAX_JOBS as u64 + offset;
                assert!(state.cancel(sound_id));
                assert!(!state.begin(sound_id));
            }
            assert!(state.reserve(u64::MAX, 1).is_err());
            assert_eq!(state.completions.len(), MAX_JOBS);
            assert_eq!(state.encoded_bytes, 0);
            assert_eq!(state.take_completions(MAX_JOBS).len(), MAX_JOBS);
        }

        assert_eq!(state.actual_starts, 0);
        assert_eq!(state.job_high_water, MAX_JOBS);
        assert_eq!(state.byte_high_water, MAX_BYTES);
        assert_eq!(state.completion_high_water, MAX_JOBS);
    }

    #[test]
    fn actual_decode_starts_and_encoded_bytes_never_exceed_configured_caps() {
        const MAX_JOBS: usize = 4;
        const MAX_BYTES: usize = 64;
        let mut state = PendingDecodeJobs::<()>::new(MAX_JOBS, MAX_BYTES);
        for sound_id in 1..=MAX_JOBS as u64 {
            state.reserve(sound_id, MAX_BYTES / MAX_JOBS).unwrap();
            assert!(state.begin(sound_id));
        }

        assert!(state.reserve(99, 1).is_err());
        assert_eq!(state.actual_starts, MAX_JOBS);
        assert_eq!(state.job_high_water, MAX_JOBS);
        assert_eq!(state.encoded_bytes, MAX_BYTES);
        assert_eq!(state.byte_high_water, MAX_BYTES);

        for sound_id in 1..=MAX_JOBS as u64 {
            assert!(state.cancel(sound_id));
            state.finish(sound_id, Ok(()));
        }
        assert_eq!(state.encoded_bytes, 0);
        assert_eq!(state.completions.len(), MAX_JOBS);
        assert_eq!(state.completion_high_water, MAX_JOBS);
    }
}
