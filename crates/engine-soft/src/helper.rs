//! A second thread that helps draw frames, kept for the life of the renderer.
//!
//! `Helper::share` runs one piece of work on the helper thread and on the
//! calling thread at the same time, and returns when both are done. The thread
//! sleeps between frames; starting a thread each frame would cost more than a
//! small frame takes to draw.
//!
//! The work borrows the frame and the scene, which do not live for `'static`,
//! so it reaches the helper as a raw pointer. That is sound for one reason,
//! which every change here must keep: `share` does not return, and does not
//! unwind, before the helper has finished with the pointer (`Wait`'s `Drop`).
//!
//! If the work panics on the helper, the panic is carried back and raised on
//! the caller, and the helper stays usable.

use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

use crate::job::Scratch;

type Work<'a> = dyn Fn(&mut Scratch) + Sync + 'a;

/// A pointer to the work being shared. Only dereferenced by the helper
/// thread while `share` is waiting for it.
struct WorkPointer(*const Work<'static>);
// SAFETY: the work is `Sync`, so calling it through a shared reference from
// another thread is allowed; `share` keeps it alive for as long as it is used.
unsafe impl Send for WorkPointer {}

#[derive(Default)]
struct State {
    work: Option<WorkPointer>,
    /// The helper has work it has not finished.
    busy: bool,
    panic: Option<Box<dyn std::any::Any + Send>>,
    quit: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    /// Work arrived, or it is time to quit.
    wake: Condvar,
    /// The helper finished its work.
    finished: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

pub(crate) struct Helper {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Helper {
    /// Start the thread. `None` when the system will not start one.
    pub(crate) fn start() -> Option<Self> {
        let shared = Arc::new(Shared::default());
        let for_thread = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("engine-soft-helper".into())
            .spawn(move || serve(&for_thread))
            .ok()?;
        Some(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// Run `work` on the helper and on this thread together, each with its
    /// own scratch, and return when both calls have returned.
    ///
    /// `&mut self` is part of the safety argument: there is one work slot and
    /// one busy flag, so a second `share` running at the same time could have
    /// its flag cleared by the first one's work finishing, and return while
    /// the helper still held its pointer. The borrow makes that a compile
    /// error.
    pub(crate) fn share(&mut self, work: &Work<'_>, scratch: &mut Scratch) {
        // SAFETY: only the lifetime changes. The helper uses the pointer
        // between here and the end of `Wait::drop`, which runs before this
        // function returns or unwinds, while `work` is still borrowed.
        let pointer = unsafe {
            std::mem::transmute::<*const Work<'_>, *const Work<'static>>(work as *const Work<'_>)
        };
        // The guard exists before the helper can see the pointer, so no
        // way out of this function skips the wait.
        let wait = Wait(&self.shared);
        {
            let mut state = self.shared.lock();
            state.work = Some(WorkPointer(pointer));
            state.busy = true;
        }
        self.shared.wake.notify_one();
        work(scratch);
        drop(wait);
        // Taken in its own statement: the lock must not be held while the
        // panic is raised, or it would be poisoned for good.
        let panic = self.shared.lock().panic.take();
        if let Some(panic) = panic {
            resume_unwind(panic);
        }
    }
}

/// Blocks, when dropped, until the helper has finished its work.
struct Wait<'a>(&'a Shared);

impl Drop for Wait<'_> {
    fn drop(&mut self) {
        let mut state = self.0.lock();
        while state.busy {
            state = self
                .0
                .finished
                .wait(state)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        // The caller's own work panicked: that panic is the one travelling.
        // One from the helper's half must not wait here for the next frame.
        if std::thread::panicking() {
            state.panic = None;
        }
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        self.shared.lock().quit = true;
        self.shared.wake.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn serve(shared: &Shared) {
    let mut scratch = Scratch::default();
    loop {
        let work = {
            let mut state = shared.lock();
            loop {
                if let Some(work) = state.work.take() {
                    break work;
                }
                if state.quit {
                    return;
                }
                state = shared
                    .wake
                    .wait(state)
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
            }
        };
        // SAFETY: `share` set this pointer from a live reference and is
        // waiting in `Wait::drop` until `busy` is cleared below.
        let result = catch_unwind(AssertUnwindSafe(|| unsafe { (*work.0)(&mut scratch) }));
        let mut state = shared.lock();
        state.panic = result.err();
        state.busy = false;
        drop(state);
        shared.finished.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn work_runs_on_both_threads_and_share_waits_for_both() {
        let mut helper = Helper::start().unwrap();
        let mut scratch = Scratch::default();
        for round in 0..200 {
            let (calls, threads) = (AtomicU32::new(0), Mutex::new(Vec::new()));
            helper.share(
                &|_| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    threads.lock().unwrap().push(std::thread::current().id());
                },
                &mut scratch,
            );
            // Both calls are over by the time `share` returns.
            assert_eq!(calls.load(Ordering::SeqCst), 2, "round {round}");
            let threads = threads.into_inner().unwrap();
            assert_ne!(threads[0], threads[1]);
        }
    }

    #[test]
    fn a_panic_on_the_helper_reaches_the_caller_and_the_helper_survives() {
        let mut helper = Helper::start().unwrap();
        let mut scratch = Scratch::default();
        let caller = std::thread::current().id();
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            helper.share(
                &|_| {
                    if std::thread::current().id() != caller {
                        panic!("helper work failed");
                    }
                },
                &mut scratch,
            );
        }));
        assert!(outcome.is_err());
        assert!(!helper.shared.state.is_poisoned());
        let calls = AtomicU32::new(0);
        helper.share(
            &|_| {
                calls.fetch_add(1, Ordering::SeqCst);
            },
            &mut scratch,
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_panic_on_both_threads_leaves_nothing_behind() {
        let mut helper = Helper::start().unwrap();
        let mut scratch = Scratch::default();
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            helper.share(&|_| panic!("work failed"), &mut scratch);
        }));
        assert!(outcome.is_err());
        // The next piece of work runs, and no old panic is raised after it.
        let calls = AtomicU32::new(0);
        helper.share(
            &|_| {
                calls.fetch_add(1, Ordering::SeqCst);
            },
            &mut scratch,
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert!(!helper.shared.state.is_poisoned());
    }
}
