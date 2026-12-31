//! Threads of the engine's own that end by themselves, such as a network link's.
//!
//! Nobody waits for them while a game runs. A host that a frontend can unload has
//! to, because its code goes away with it.

use std::io;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Every thread that was not joined yet.
static THREADS: Mutex<Vec<JoinHandle<()>>> = Mutex::new(Vec::new());
/// Changes only while `THREADS` is locked, so no thread starts unseen.
static ENDING: AtomicBool = AtomicBool::new(false);
/// Held by the one call of [`end_all`] that runs.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Starts `work` on a thread of its own, unless all threads are being ended. It has
/// to look at [`ending`] every now and then.
pub fn spawn(name: &str, work: impl FnOnce() + Send + 'static) -> io::Result<()> {
    let mut threads = lock(&THREADS);
    if ENDING.load(Ordering::SeqCst) {
        return Err(io::Error::other("the game is being unloaded"));
    }
    // Joined and not only forgotten: a finished thread may still run its last
    // instructions, and this waits for them.
    for finished in threads.extract_if(.., |thread| thread.is_finished()) {
        let _ = finished.join();
    }
    threads.push(thread::Builder::new().name(name.into()).spawn(work)?);
    Ok(())
}

/// `recv_timeout` for a thread that looks at something else in between, over and over.
/// It may give up early.
pub fn receive_within<T>(receiver: &Receiver<T>, longest: Duration) -> Result<T, RecvTimeoutError> {
    if !cfg!(target_os = "vita") {
        return receiver.recv_timeout(longest);
    }
    // A timed wait there looks at two different clocks and so wakes every half a
    // millisecond, on a console where that is a good part of a core. A sleep is right.
    const NAP: Duration = Duration::from_millis(4);
    match receiver.try_recv() {
        Ok(value) => Ok(value),
        Err(TryRecvError::Disconnected) => Err(RecvTimeoutError::Disconnected),
        Err(TryRecvError::Empty) => {
            thread::sleep(longest.min(NAP));
            Err(RecvTimeoutError::Timeout)
        }
    }
}

/// Whether every thread of [`spawn`] has to end now, whatever it works for.
pub fn ending() -> bool {
    ENDING.load(Ordering::SeqCst)
}

/// Ends every thread of [`spawn`] and returns when none is left. `slow` is called
/// once when that takes longer than `expected`; it still waits then, because
/// unloading code that runs crashes the frontend.
pub fn end_all(expected: Duration, slow: impl FnOnce()) {
    let _one = lock(&ONE_AT_A_TIME);
    let threads = {
        let mut threads = lock(&THREADS);
        ENDING.store(true, Ordering::SeqCst);
        std::mem::take(&mut *threads)
    };
    let late = Instant::now() + expected;
    let mut slow = Some(slow);
    for thread in threads {
        while !thread.is_finished() {
            if Instant::now() >= late {
                if let Some(slow) = slow.take() {
                    // Whatever it does, the threads are joined.
                    let _ = catch_unwind(AssertUnwindSafe(slow));
                }
            }
            thread::sleep(Duration::from_millis(1));
        }
        // A panic was already reported by its thread.
        let _ = thread.join();
    }
    let _threads = lock(&THREADS);
    ENDING.store(false, Ordering::SeqCst);
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::Arc;

    #[test]
    fn ends_the_threads_and_waits_for_them() {
        let ended = Arc::new(AtomicBool::new(false));
        let thread_ended = ended.clone();
        spawn("finished", || {}).unwrap();
        spawn("test", move || {
            while !ending() {
                thread::sleep(Duration::from_millis(1));
            }
            assert!(spawn("too late", || {}).is_err());
            thread::sleep(Duration::from_millis(50));
            thread_ended.store(true, Ordering::SeqCst);
        })
        .unwrap();
        let slow = Cell::new(false);
        end_all(Duration::from_millis(10), || {
            slow.set(true);
            panic!("a report that fails changes nothing");
        });
        assert!(ended.load(Ordering::SeqCst) && slow.get());
        spawn("the next game's", || {}).unwrap();
        end_all(Duration::from_secs(10), || panic!("it is quick"));
    }
}
