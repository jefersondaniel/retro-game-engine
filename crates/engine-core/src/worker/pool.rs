//! One-shot jobs spread over a pool of workers.
//!
//! A `Job` is a pure function from input to output, such as parsing a binary
//! file. `JobPool` runs it on several `JobWorker<J>` actors, sends each job to
//! the least busy one, and tags replies with a `JobId`. A job's own error is
//! its result; a worker that panics loses its queued jobs, which are reported
//! as failed, and the pool keeps using the other workers.

use std::collections::VecDeque;
use std::marker::PhantomData;

use super::{Outbox, Worker, WorkerError, WorkerHandle, WorkerMessage, WorkerStatus};

/// Stateless background work: one input, one output. Register it with
/// `WorkerRegistry::add_job` and run it through `ctx.workers.pool::<J>(n)`.
pub trait Job: 'static {
    /// Stable name, with the same rules as `Worker::NAME`.
    const NAME: &'static str;
    /// What the game submits.
    type Input: WorkerMessage;
    /// What the job produces.
    type Output: WorkerMessage;

    /// Do the work. Runs on a worker, never on the game thread (except in
    /// the inline fallback). An error becomes this job's result.
    fn run(input: Self::Input) -> anyhow::Result<Self::Output>;
}

/// Identifies one submitted job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JobId(u64);

pub(crate) struct JobWorker<J>(PhantomData<fn() -> J>);

impl<J: Job> Worker for JobWorker<J> {
    const NAME: &'static str = J::NAME;
    type Start = ();
    type In = (u64, J::Input);
    type Out = (u64, Result<J::Output, String>);

    fn start(_: (), _: &mut Outbox<Self::Out>) -> anyhow::Result<Self> {
        Ok(Self(PhantomData))
    }

    fn receive(
        &mut self,
        (id, input): Self::In,
        out: &mut Outbox<Self::Out>,
    ) -> anyhow::Result<()> {
        out.send((id, J::run(input).map_err(|error| format!("{error:#}"))));
        Ok(())
    }
}

/// Workers running one kind of `Job`. Dropping the pool releases their
/// handles. Work already sent to a thread may still finish.
pub struct JobPool<J: Job> {
    workers: Vec<WorkerHandle<JobWorker<J>>>,
    /// Jobs sent to each worker and not yet finished, in send order.
    waiting: Vec<VecDeque<JobId>>,
    /// Jobs lost with a failed worker, reported before other results.
    lost: VecDeque<(JobId, String)>,
    next_id: u64,
}

impl<J: Job> std::fmt::Debug for JobPool<J> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JobPool")
            .field("name", &J::NAME)
            .field("workers", &self.workers.len())
            .field("pending", &self.pending())
            .finish()
    }
}

impl<J: Job> JobPool<J> {
    pub(crate) fn new(workers: Vec<WorkerHandle<JobWorker<J>>>) -> Self {
        let waiting = workers.iter().map(|_| VecDeque::new()).collect();
        Self {
            workers,
            waiting,
            lost: VecDeque::new(),
            next_id: 0,
        }
    }

    /// Queue `input` on the least busy worker. Fails when every worker is
    /// full or has failed; nothing is queued then.
    pub fn submit(&mut self, input: J::Input) -> Result<JobId, WorkerError> {
        let Some(index) = (0..self.workers.len())
            .filter(|&index| self.workers[index].can_send())
            .min_by_key(|&index| self.workers[index].pending())
        else {
            return Err(self.unavailable());
        };
        let id = JobId(self.next_id);
        self.workers[index].send((id.0, input))?;
        self.next_id += 1;
        self.waiting[index].push_back(id);
        Ok(id)
    }

    /// Whether a worker has room and has not failed. Encoding the job
    /// can still fail.
    pub fn can_submit(&self) -> bool {
        self.workers.iter().any(WorkerHandle::can_send)
    }

    /// The next finished job, in no particular order across workers.
    pub fn next_finished(&mut self) -> Option<(JobId, Result<J::Output, String>)> {
        if let Some((id, reason)) = self.lost.pop_front() {
            return Some((id, Err(reason)));
        }
        for index in 0..self.workers.len() {
            if let Some((raw, result)) = self.workers[index].next_message() {
                let id = JobId(raw);
                let waiting = &mut self.waiting[index];
                if let Some(position) = waiting.iter().position(|&queued| queued == id) {
                    waiting.remove(position);
                }
                return Some((id, result));
            }
            if let WorkerStatus::Failed(reason) = self.workers[index].status() {
                for id in self.waiting[index].drain(..) {
                    self.lost
                        .push_back((id, format!("the worker running this job failed: {reason}")));
                }
            }
        }
        self.lost.pop_front().map(|(id, reason)| (id, Err(reason)))
    }

    /// Take unread job results as you iterate. Hosts collect new results
    /// between frames. Results from different workers can arrive in any order.
    pub fn finished(&mut self) -> impl Iterator<Item = (JobId, Result<J::Output, String>)> + '_ {
        std::iter::from_fn(move || self.next_finished())
    }

    /// Jobs submitted and not yet taken through `finished` or `next_finished`.
    pub fn pending(&self) -> usize {
        self.waiting.iter().map(VecDeque::len).sum::<usize>() + self.lost.len()
    }

    /// Number of workers in the pool, including failed ones.
    pub fn size(&self) -> usize {
        self.workers.len()
    }

    fn unavailable(&self) -> WorkerError {
        let failure = self
            .workers
            .iter()
            .find_map(|worker| match worker.status() {
                WorkerStatus::Failed(reason) => Some(reason),
                _ => None,
            });
        let all_failed = self
            .workers
            .iter()
            .all(|worker| matches!(worker.status(), WorkerStatus::Failed(_)));
        match failure {
            Some(reason) if all_failed => WorkerError::Failed {
                name: J::NAME,
                reason,
            },
            _ => WorkerError::MailboxFull { name: J::NAME },
        }
    }
}
