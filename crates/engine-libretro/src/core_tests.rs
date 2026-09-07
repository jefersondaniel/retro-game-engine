//! Thread-affinity and quarantined teardown checks without a graphics context.
//!
//! A non-Send game and TLS drop sentinel prove that moving the ABI proxy does
//! not move its engine state. Actual frontend/GL callbacks have harness tests.

use super::*;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

struct LocalGame {
    _not_send: Rc<()>,
}
impl Game for LocalGame {
    fn new(_: &mut engine_core::FrameContext<'_>) -> anyhow::Result<Self> {
        Ok(Self {
            _not_send: Rc::new(()),
        })
    }
    fn frame(&mut self, _: &mut engine_core::FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

struct DropSentinel(Arc<Mutex<Vec<ThreadId>>>);
impl Drop for DropSentinel {
    fn drop(&mut self) {
        self.0.lock().unwrap().push(thread::current().id());
    }
}

fn seed_owner() -> (EngineCore<LocalGame>, Arc<Mutex<Vec<ThreadId>>>) {
    let mut core = EngineCore::<LocalGame>::default();
    core.owner = Some(thread::current().id());
    let drops = Arc::new(Mutex::new(Vec::new()));
    SESSION.with(|slot| {
        assert!(
            slot.borrow().is_none(),
            "test must start without a live TLS session"
        );
        *slot.borrow_mut() = Some((core.token, Box::new(DropSentinel(drops.clone()))));
    });
    (core, drops)
}

fn assert_quarantined(core: &EngineCore<LocalGame>, drops: &Arc<Mutex<Vec<ThreadId>>>) {
    assert!(drops.lock().unwrap().is_empty());
    SESSION.with(|slot| {
        assert_eq!(
            slot.borrow().as_ref().map(|(token, _)| *token),
            Some(core.token)
        );
    });
}

fn assert_owner_cleanup(mut core: EngineCore<LocalGame>, drops: Arc<Mutex<Vec<ThreadId>>>) {
    let owner = thread::current().id();
    core.cleanup();
    assert_eq!(*drops.lock().unwrap(), vec![owner]);
    SESSION.with(|slot| assert!(slot.borrow().is_none()));
    core.cleanup();
    assert_eq!(drops.lock().unwrap().len(), 1, "cleanup is idempotent");
}

#[test]
fn session_access_on_wrong_thread_rejects_before_entering_runtime() {
    let (core, drops) = seed_owner();
    let core = thread::spawn(move || {
        let error = core
            .with_session::<()>(|_| panic!("foreign runtime access"))
            .unwrap_err();
        assert!(error.to_string().contains("owner thread"));
        SESSION.with(|slot| assert!(slot.borrow().is_none()));
        core
    })
    .join()
    .unwrap();
    assert_quarantined(&core, &drops);
    assert_owner_cleanup(core, drops);
}

#[test]
fn wrong_thread_unload_quarantines_until_owner_cleanup() {
    let (core, drops) = seed_owner();
    let core = thread::spawn(move || {
        let mut core = core;
        Core::unload_game(&mut core);
        assert!(core.failed);
        core
    })
    .join()
    .unwrap();
    assert_quarantined(&core, &drops);
    assert_owner_cleanup(core, drops);
}

#[test]
fn wrong_thread_deinit_quarantines_until_owner_cleanup() {
    let (core, drops) = seed_owner();
    let core = thread::spawn(move || {
        let mut core = core;
        Core::deinit(&mut core);
        assert!(core.failed);
        core
    })
    .join()
    .unwrap();
    assert_quarantined(&core, &drops);
    assert_owner_cleanup(core, drops);
}

#[test]
fn wrong_thread_reset_does_not_schedule_reconstruction() {
    let (core, drops) = seed_owner();
    let core = thread::spawn(move || {
        let mut core = core;
        Core::reset(&mut core);
        assert!(core.failed);
        assert!(!core.soft_reset);
        core
    })
    .join()
    .unwrap();
    assert_quarantined(&core, &drops);
    assert_owner_cleanup(core, drops);
}

#[test]
fn stale_proxy_cannot_destroy_a_different_session() {
    let (core, drops) = seed_owner();
    let mut stale = EngineCore::<LocalGame>::default();
    stale.owner = Some(thread::current().id());
    let error = stale
        .with_session::<()>(|_| panic!("stale runtime access"))
        .unwrap_err();
    assert!(error.to_string().contains("stale libretro session"));
    stale.cleanup();
    assert_quarantined(&core, &drops);
    assert_owner_cleanup(core, drops);
}
