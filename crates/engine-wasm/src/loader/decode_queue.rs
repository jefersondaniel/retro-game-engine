//! Time-budgeted scheduling of asset decode work on the browser main thread.
//!
//! Fetches finish asynchronously, but decoding (PNG/JPEG, TTF parsing, custom
//! `Loader::load`) is synchronous Rust. Running each decode as soon as its bytes
//! arrive lets a burst of responses stack many decodes into one browser task,
//! stalling rendering for their combined time. Instead, finished fetches queue a
//! decode job here. A `setTimeout(0)` macrotask runs jobs until the per-task
//! budget is spent (always at least one), then yields so the browser can draw
//! before the next task continues.
//!
//! This bounds the stall to roughly one budget, or one job when a single asset
//! decodes slower than the budget. Moving decoding off the main thread is
//! tracked in the backlog ("Wasm Off-Main-Thread Decoding").

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

/// Decode time one macrotask may spend before yielding: half a 60 Hz frame.
const DECODE_BUDGET_MS: f64 = 8.0;

pub(super) type DecodeJob = Box<dyn FnOnce()>;

/// Shared handle for queuing decode jobs; cheap to clone into load futures.
#[derive(Clone)]
pub(crate) struct DecodeScheduler {
    inner: Rc<SchedulerInner>,
}

struct SchedulerInner {
    jobs: RefCell<VecDeque<DecodeJob>>,
    scheduled: Cell<bool>,
    // Created once and reused for every scheduled task. It holds only a weak
    // reference back, so dropping the scheduler drops the callback too.
    callback: RefCell<Option<Closure<dyn FnMut()>>>,
}

impl DecodeScheduler {
    pub(crate) fn new() -> Self {
        let inner = Rc::new(SchedulerInner {
            jobs: RefCell::new(VecDeque::new()),
            scheduled: Cell::new(false),
            callback: RefCell::new(None),
        });
        let weak = Rc::downgrade(&inner);
        let callback =
            Closure::wrap(Box::new(move || run_scheduled_task(&weak)) as Box<dyn FnMut()>);
        *inner.callback.borrow_mut() = Some(callback);
        Self { inner }
    }

    pub(super) fn push(&self, job: DecodeJob) {
        self.inner.jobs.borrow_mut().push_back(job);
        schedule(&self.inner);
    }
}

fn schedule(inner: &SchedulerInner) {
    if inner.scheduled.replace(true) {
        return;
    }
    let scheduled = web_sys::window().and_then(|window| {
        let callback = inner.callback.borrow();
        let callback = callback.as_ref()?;
        window
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                callback.as_ref().unchecked_ref(),
                0,
            )
            .ok()
    });
    if scheduled.is_none() {
        // No timer available (no window): decode now rather than never.
        inner.scheduled.set(false);
        run_jobs_within_budget(&inner.jobs, DECODE_BUDGET_MS, || f64::INFINITY);
        if !inner.jobs.borrow().is_empty() {
            schedule(inner);
        }
    }
}

fn run_scheduled_task(inner: &Weak<SchedulerInner>) {
    let Some(inner) = inner.upgrade() else {
        return;
    };
    inner.scheduled.set(false);
    run_jobs_within_budget(&inner.jobs, DECODE_BUDGET_MS, now_ms);
    if !inner.jobs.borrow().is_empty() {
        schedule(&inner);
    }
}

pub(super) fn now_ms() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map(|performance| performance.now())
        .unwrap_or(0.0)
}

/// Run queued jobs until `budget_ms` has elapsed, always running at least one.
/// Jobs may queue more jobs; those run in a later task. Returns jobs run.
pub(super) fn run_jobs_within_budget(
    jobs: &RefCell<VecDeque<DecodeJob>>,
    budget_ms: f64,
    mut now: impl FnMut() -> f64,
) -> usize {
    let started = now();
    let mut ran = 0;
    // Only jobs queued before this task started run now, so a job that keeps
    // re-queuing work cannot extend the task.
    let available = jobs.borrow().len();
    while ran < available {
        if ran > 0 && now() - started >= budget_ms {
            break;
        }
        // Release the borrow before running: jobs may push new jobs.
        let Some(job) = jobs.borrow_mut().pop_front() else {
            break;
        };
        job();
        ran += 1;
    }
    ran
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fake clock: each job advances it by its cost.
    fn queue_with_costs(
        clock: &Rc<Cell<f64>>,
        costs: &[f64],
        log: &Rc<RefCell<Vec<usize>>>,
    ) -> RefCell<VecDeque<DecodeJob>> {
        let jobs = RefCell::new(VecDeque::new());
        for (index, cost) in costs.iter().copied().enumerate() {
            let clock = Rc::clone(clock);
            let log = Rc::clone(log);
            jobs.borrow_mut().push_back(Box::new(move || {
                clock.set(clock.get() + cost);
                log.borrow_mut().push(index);
            }) as DecodeJob);
        }
        jobs
    }

    #[test]
    fn runs_jobs_until_the_budget_is_spent() {
        let clock = Rc::new(Cell::new(0.0));
        let log = Rc::new(RefCell::new(Vec::new()));
        let jobs = queue_with_costs(&clock, &[3.0, 3.0, 3.0, 3.0], &log);

        let ran = run_jobs_within_budget(&jobs, 8.0, || clock.get());

        assert_eq!(
            ran, 3,
            "third job starts at 6 ms, fourth would start at 9 ms"
        );
        assert_eq!(*log.borrow(), vec![0, 1, 2]);
        assert_eq!(jobs.borrow().len(), 1);
    }

    #[test]
    fn always_runs_one_job_even_when_it_exceeds_the_budget() {
        let clock = Rc::new(Cell::new(0.0));
        let log = Rc::new(RefCell::new(Vec::new()));
        let jobs = queue_with_costs(&clock, &[40.0, 1.0], &log);

        assert_eq!(run_jobs_within_budget(&jobs, 8.0, || clock.get()), 1);
        assert_eq!(run_jobs_within_budget(&jobs, 8.0, || clock.get()), 1);
        assert_eq!(*log.borrow(), vec![0, 1]);
    }

    #[test]
    fn jobs_queued_while_running_wait_for_the_next_task() {
        let clock = Rc::new(Cell::new(0.0));
        let jobs: Rc<RefCell<VecDeque<DecodeJob>>> = Rc::new(RefCell::new(VecDeque::new()));
        let requeue = Rc::clone(&jobs);
        jobs.borrow_mut().push_back(Box::new(move || {
            requeue.borrow_mut().push_back(Box::new(|| {}));
        }));

        assert_eq!(run_jobs_within_budget(&jobs, 8.0, || clock.get()), 1);
        assert_eq!(jobs.borrow().len(), 1);
    }

    #[test]
    fn empty_queue_runs_nothing() {
        let jobs = RefCell::new(VecDeque::new());
        assert_eq!(run_jobs_within_budget(&jobs, 8.0, || 0.0), 0);
    }
}
