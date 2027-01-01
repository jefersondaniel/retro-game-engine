//! The game side of workers: `Workers` (`ctx.workers`) and `WorkerHandle`.
//!
//! Each handle shares one `Slot` with `Workers`. `send` goes straight to the
//! link, so threads can start work immediately. `Workers::pump` collects
//! replies before each frame. Reads consume replies during `Game::frame`.
//! Dropping a handle releases its slot and asks the executor to stop the
//! worker. Everything here is game-thread-only.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::marker::PhantomData;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

use super::executor::{LinkEvent, Payload, PayloadKind, WorkerExecutor, WorkerLink};
use super::inline::InlineExecutor;
use super::pool::{Job, JobPool};
use super::registry::WorkerRegistry;
use super::{Worker, WorkerError, WorkerStatus, MAX_WORKERS, WORKER_MAILBOX_CAPACITY};

/// Starts background workers, available as `ctx.workers`.
pub struct Workers {
    registry: Arc<WorkerRegistry>,
    executor: Box<dyn WorkerExecutor>,
    slots: Vec<Weak<RefCell<Slot>>>,
    events: Vec<LinkEvent>,
}

impl std::fmt::Debug for Workers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Workers")
            .field("registry", &self.registry)
            .field("running", &self.running())
            .finish()
    }
}

impl Default for Workers {
    /// No registered workers; every `spawn` fails with `NotRegistered`.
    fn default() -> Self {
        Self::inline(WorkerRegistry::new())
    }
}

impl Workers {
    /// Host constructor: run `registry`'s workers through `executor`.
    #[doc(hidden)]
    pub fn new(registry: Arc<WorkerRegistry>, executor: Box<dyn WorkerExecutor>) -> Self {
        Self {
            registry,
            executor,
            slots: Vec::new(),
            events: Vec::new(),
        }
    }

    /// Run workers on the calling thread during `pump`, for tests. Messages
    /// are encoded exactly as for a Web Worker. Panics on an invalid registry.
    pub fn inline(registry: WorkerRegistry) -> Self {
        let registry = registry
            .validated()
            .unwrap_or_else(|error| panic!("{error}"));
        let executor = InlineExecutor::new(Arc::clone(&registry));
        Self::new(registry, Box::new(executor))
    }

    /// Start a worker added in `Game::workers`. It reports
    /// `WorkerStatus::Starting` until it runs; messages sent meanwhile wait.
    pub fn spawn<W: Worker>(&mut self, start: W::Start) -> Result<WorkerHandle<W>, WorkerError> {
        self.ensure_room(1)?;
        Ok(WorkerHandle {
            slot: self.spawn_slot::<W>(start)?,
            _worker: PhantomData,
        })
    }

    /// Start `size` workers for jobs added with `WorkerRegistry::add_job`.
    /// A size of zero starts one worker.
    pub fn pool<J: Job>(&mut self, size: usize) -> Result<JobPool<J>, WorkerError> {
        self.ensure_room(size.max(1))?;
        let mut handles = Vec::with_capacity(size.max(1));
        for _ in 0..size.max(1) {
            handles.push(self.spawn::<super::pool::JobWorker<J>>(())?);
        }
        Ok(JobPool::new(handles))
    }

    /// Whether workers run off the game thread: on a thread of their own, or
    /// in a Web Worker. `false` when they run inside the frame instead, where
    /// a slow `receive` delays it: under `Workers::inline`, and in a browser
    /// from the moment a Web Worker could not be created or did not boot. It
    /// can turn `false` during a run and never turns back, so a game that
    /// depends on background work checks it every frame, and can then drop its
    /// handles and tell the player instead of doing that work in its frames.
    pub fn run_in_background(&self) -> bool {
        self.executor.runs_in_background()
    }

    /// Occupied slots in this instance, including failed workers whose
    /// handles are still held.
    pub fn running(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.strong_count() > 0)
            .count()
    }

    /// Collect worker replies. Hosts call this once before each frame; tests
    /// call it to advance `Workers::inline`.
    pub fn pump(&mut self) {
        self.executor.pump();
        let events = &mut self.events;
        self.slots.retain(|slot| {
            let Some(slot) = slot.upgrade() else {
                return false;
            };
            slot.borrow_mut().collect(events);
            true
        });
    }

    /// Stop every worker and wait up to `timeout` for their current messages.
    /// Returns whether all finished.
    #[doc(hidden)]
    pub fn shutdown(&mut self, timeout: Duration) -> bool {
        for slot in self.slots.drain(..).filter_map(|slot| slot.upgrade()) {
            let mut slot = slot.borrow_mut();
            slot.link.stop();
            slot.fail("the host stopped all workers".to_owned());
        }
        self.executor.shutdown(timeout)
    }

    fn ensure_room(&mut self, count: usize) -> Result<(), WorkerError> {
        self.slots.retain(|slot| slot.strong_count() > 0);
        if self.slots.len() + count > MAX_WORKERS {
            return Err(WorkerError::TooManyWorkers);
        }
        Ok(())
    }

    fn spawn_slot<W: Worker>(&mut self, start: W::Start) -> Result<Rc<RefCell<Slot>>, WorkerError> {
        let name = W::NAME;
        if !self.registry.contains::<W>() {
            return Err(WorkerError::NotRegistered { name });
        }
        let kind = self.executor.payload_kind();
        let start =
            Payload::pack(start, kind).map_err(|reason| WorkerError::Encode { name, reason })?;
        let link = self
            .executor
            .spawn(name, start)
            .map_err(|error| WorkerError::SpawnFailed {
                name,
                reason: format!("{error:#}"),
            })?;
        let slot = Rc::new(RefCell::new(Slot {
            name,
            link,
            kind,
            status: WorkerStatus::Starting,
            received: VecDeque::new(),
            in_flight: 0,
        }));
        self.slots.push(Rc::downgrade(&slot));
        Ok(slot)
    }
}

struct Slot {
    name: &'static str,
    link: Box<dyn WorkerLink>,
    kind: PayloadKind,
    status: WorkerStatus,
    received: VecDeque<Payload>,
    /// Messages sent and not yet handled; bounded by the mailbox capacity.
    in_flight: usize,
}

impl Slot {
    fn collect(&mut self, events: &mut Vec<LinkEvent>) {
        self.link.poll(events);
        for event in events.drain(..) {
            match event {
                LinkEvent::Started => {
                    if self.status == WorkerStatus::Starting {
                        self.status = WorkerStatus::Running;
                    }
                }
                LinkEvent::Output(payload) => self.received.push_back(payload),
                LinkEvent::Handled => self.in_flight = self.in_flight.saturating_sub(1),
                LinkEvent::Failed(reason) => self.fail(reason),
            }
        }
    }

    fn fail(&mut self, reason: String) {
        if !matches!(self.status, WorkerStatus::Failed(_)) {
            self.status = WorkerStatus::Failed(reason);
        }
        self.in_flight = 0;
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.link.stop();
    }
}

/// The game's connection to a worker. Dropping the handle releases its
/// slot. A thread may still process queued messages. A Web Worker can
/// stop immediately.
pub struct WorkerHandle<W: Worker> {
    slot: Rc<RefCell<Slot>>,
    _worker: PhantomData<fn() -> W>,
}

impl<W: Worker> std::fmt::Debug for WorkerHandle<W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let slot = self.slot.borrow();
        f.debug_struct("WorkerHandle")
            .field("name", &slot.name)
            .field("status", &slot.status)
            .field("pending", &slot.in_flight)
            .finish()
    }
}

impl<W: Worker> WorkerHandle<W> {
    /// Queue `message`. Nothing is queued if the worker failed, the
    /// mailbox is full, or encoding fails.
    pub fn send(&mut self, message: W::In) -> Result<(), WorkerError> {
        let mut slot = self.slot.borrow_mut();
        let name = slot.name;
        if let WorkerStatus::Failed(reason) = &slot.status {
            return Err(WorkerError::Failed {
                name,
                reason: reason.clone(),
            });
        }
        if slot.in_flight >= WORKER_MAILBOX_CAPACITY {
            return Err(WorkerError::MailboxFull { name });
        }
        let payload = Payload::pack(message, slot.kind)
            .map_err(|reason| WorkerError::Encode { name, reason })?;
        slot.link.send(payload);
        slot.in_flight += 1;
        Ok(())
    }

    /// Whether the worker has room and has not failed. `send` can still
    /// fail to encode the message.
    pub fn can_send(&self) -> bool {
        let slot = self.slot.borrow();
        !matches!(slot.status, WorkerStatus::Failed(_)) && slot.in_flight < WORKER_MAILBOX_CAPACITY
    }

    /// The oldest unread message from the worker.
    pub fn next_message(&mut self) -> Option<W::Out> {
        let mut slot = self.slot.borrow_mut();
        let payload = slot.received.pop_front()?;
        slot.unpack::<W::Out>(payload)
    }

    /// Take unread replies, oldest first. Each iteration removes one
    /// reply. Dropping the iterator leaves the rest unread. Hosts collect
    /// new replies before the next frame.
    pub fn messages(&mut self) -> impl Iterator<Item = W::Out> + '_ {
        std::iter::from_fn(move || self.next_message())
    }

    /// The newest unread message, discarding older ones; useful when only the
    /// latest result matters, such as a physics snapshot.
    pub fn latest(&mut self) -> Option<W::Out> {
        let mut slot = self.slot.borrow_mut();
        let payload = slot.received.pop_back()?;
        slot.received.clear();
        slot.unpack::<W::Out>(payload)
    }

    /// Whether the worker is starting, running, or failed.
    pub fn status(&self) -> WorkerStatus {
        self.slot.borrow().status.clone()
    }

    /// Messages sent whose completion has not yet been collected.
    /// Worker failure clears this count.
    pub fn pending(&self) -> usize {
        self.slot.borrow().in_flight
    }
}

impl Slot {
    /// A reply that cannot be decoded means the two sides disagree on types;
    /// stop the worker rather than guess.
    fn unpack<T: super::WorkerMessage>(&mut self, payload: Payload) -> Option<T> {
        match payload.unpack::<T>() {
            Ok(message) => Some(message),
            Err(reason) => {
                self.received.clear();
                self.link.stop();
                self.fail(reason);
                None
            }
        }
    }
}
