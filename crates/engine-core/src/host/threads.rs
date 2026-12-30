//! Threads of the engine's own that end by themselves, such as a network link's.
//!
//! Nobody waits for them while a game runs. A host that a frontend can unload has
//! to, because its code goes away with it.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

static THREADS: Mutex<Vec<JoinHandle<()>>> = Mutex::new(Vec::new());

/// Starts `work` on a thread that [`wait_for_all`] knows of.
pub fn spawn(name: &str, work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    let thread = thread::Builder::new().name(name.into()).spawn(work)?;
    let mut threads = threads();
    threads.retain(|thread| !thread.is_finished());
    threads.push(thread);
    Ok(())
}

/// Waits until every thread of [`spawn`] has ended, and says whether all did in time.
/// What keeps them running has to be dropped before.
#[must_use]
pub fn wait_for_all(timeout: Duration) -> bool {
    let end = Instant::now() + timeout;
    let waiting = std::mem::take(&mut *threads());
    let mut left = Vec::new();
    for thread in waiting {
        while !thread.is_finished() && Instant::now() < end {
            thread::sleep(Duration::from_millis(1));
        }
        if thread.is_finished() {
            // Also waits for the last instructions. A panic was reported by its thread.
            let _ = thread.join();
        } else {
            left.push(thread);
        }
    }
    let all = left.is_empty();
    threads().append(&mut left);
    all
}

fn threads() -> MutexGuard<'static, Vec<JoinHandle<()>>> {
    THREADS.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn waits_until_the_threads_have_ended() {
        let (stop, stopped) = mpsc::channel::<()>();
        spawn("test", move || {
            let _ = stopped.recv();
        })
        .unwrap();
        assert!(!wait_for_all(Duration::from_millis(20)), "it still runs");
        drop(stop);
        assert!(wait_for_all(Duration::from_secs(10)));
    }
}
