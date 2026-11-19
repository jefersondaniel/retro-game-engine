//! WebAudio unlock state for the wasm audio backend.
//!
//! Browser audio requires a user gesture before playback is reliable. This
//! module keeps that policy private to the wasm backend: old playback requests
//! are suppressed, resume attempts are bounded, and the pure state machine is
//! unit-testable without WebAudio.
//!
//! A `resume()` the browser does not allow yet neither starts the context nor
//! fails: its promise stays pending until the context starts (Web Audio,
//! `resume()`). So a pending attempt never blocks the next gesture's, and the
//! context's own `statechange` says when it runs. The browser may also stop
//! it again later, as iOS does for a call or when the page goes to the
//! background; the next gesture then starts it again.

use std::cell::RefCell;
use std::rc::Rc;

use engine_core::BackendStartGate;
use js_sys::Reflect;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{AudioContext, EventTarget};

use crate::browser::EventListener;
use crate::diagnostics::Diagnostics;

/// `BaseAudioContext.state` while the context plays.
const RUNNING: &str = "running";

const FAILED_COOLDOWN_IGNORED_GESTURES: u8 = 2;

#[derive(Clone)]
pub(crate) struct WebAudioUnlock {
    context: AudioContext,
    state: Rc<RefCell<UnlockStateMachine>>,
    diagnostics: Diagnostics,
    _state_changes: Option<Rc<EventListener>>,
}

impl WebAudioUnlock {
    pub(crate) fn new(context: AudioContext, diagnostics: Diagnostics) -> Self {
        let mut machine = UnlockStateMachine::new();
        // A browser that lets the page play sound already starts it running.
        machine.context_state_changed(is_running(&context));
        let state = Rc::new(RefCell::new(machine));
        let target: EventTarget = context.clone().unchecked_into();
        let state_changes = EventListener::new(&target, "statechange", {
            let context = context.clone();
            let state = Rc::clone(&state);
            move |_event| {
                state
                    .borrow_mut()
                    .context_state_changed(is_running(&context));
            }
        });
        let state_changes = match state_changes {
            Ok(listener) => Some(Rc::new(listener)),
            Err(error) => {
                // The unlock still works from resume(); only a later stop
                // by the browser goes unseen.
                engine_core::log::warn!("{error:#}");
                None
            }
        };
        Self {
            context,
            state,
            diagnostics,
            _state_changes: state_changes,
        }
    }

    pub(crate) fn playback_start_gate(&self) -> BackendStartGate {
        if self.state.borrow().is_unlocked() {
            return BackendStartGate::Open;
        }
        if self.state.borrow_mut().notice_suppressed_playback() {
            self.diagnostics.audio_locked_playback_suppressed();
        }
        BackendStartGate::Suppress
    }

    pub(crate) fn is_unlocked(&self) -> bool {
        self.state.borrow().is_unlocked()
    }

    pub(crate) fn resume(&self) {
        if !self.state.borrow_mut().request_resume() {
            return;
        }
        self.diagnostics.audio_resume_requested();
        // Called now, inside the gesture's listener, and only awaited later: a
        // future first runs after the listener returns, when an action that
        // ran after this one (entering fullscreen) may have consumed the
        // gesture's activation.
        let resumed = self.context.resume();
        let context = self.context.clone();
        let state = Rc::clone(&self.state);
        let diagnostics = self.diagnostics.clone();
        spawn_local(async move {
            match resumed {
                Ok(promise) => match JsFuture::from(promise).await {
                    // A late answer: the browser may have stopped the
                    // context again since, so its state decides.
                    Ok(_) => {
                        let running = is_running(&context);
                        state.borrow_mut().context_state_changed(running);
                        if running {
                            diagnostics.audio_resume_succeeded();
                        }
                    }
                    Err(error) => {
                        state.borrow_mut().resume_failed();
                        diagnostics.audio_resume_failed(format_args!("{error:?}"));
                    }
                },
                Err(error) => {
                    state.borrow_mut().resume_failed();
                    diagnostics.audio_resume_failed(format_args!("{error:?}"));
                }
            }
        });
    }
}

/// `context.state`, read as a string: iOS has an `interrupted` state that
/// `web_sys::AudioContextState` cannot name.
fn is_running(context: &AudioContext) -> bool {
    Reflect::get(context, &"state".into())
        .ok()
        .and_then(|state| state.as_string())
        .is_some_and(|state| state == RUNNING)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnlockState {
    Locked,
    ResumePending,
    Unlocked,
    FailedCooldown { ignored_gestures: u8 },
}

#[derive(Debug)]
struct UnlockStateMachine {
    state: UnlockState,
    suppression_notice_emitted: bool,
}

impl UnlockStateMachine {
    fn new() -> Self {
        Self {
            state: UnlockState::Locked,
            suppression_notice_emitted: false,
        }
    }

    fn is_unlocked(&self) -> bool {
        matches!(self.state, UnlockState::Unlocked)
    }

    fn notice_suppressed_playback(&mut self) -> bool {
        if self.suppression_notice_emitted {
            false
        } else {
            self.suppression_notice_emitted = true;
            true
        }
    }

    fn request_resume(&mut self) -> bool {
        match self.state {
            UnlockState::Locked => {
                self.state = UnlockState::ResumePending;
                true
            }
            UnlockState::FailedCooldown { ignored_gestures } => {
                if ignored_gestures >= FAILED_COOLDOWN_IGNORED_GESTURES {
                    self.state = UnlockState::ResumePending;
                    true
                } else {
                    self.state = UnlockState::FailedCooldown {
                        ignored_gestures: ignored_gestures + 1,
                    };
                    false
                }
            }
            // The earlier attempt may have come without activation and wait
            // forever; this gesture's may be allowed.
            UnlockState::ResumePending => true,
            UnlockState::Unlocked => false,
        }
    }

    fn resume_failed(&mut self) {
        // Another attempt may have started the context meanwhile.
        if self.state != UnlockState::Unlocked {
            self.state = UnlockState::FailedCooldown {
                ignored_gestures: 0,
            };
        }
    }

    /// The context started or stopped, whoever made it.
    fn context_state_changed(&mut self, running: bool) {
        if running {
            self.state = UnlockState::Unlocked;
        } else if self.state == UnlockState::Unlocked {
            self.state = UnlockState::Locked;
        }
    }
}

impl Default for UnlockStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suppression_notice_emits_once_until_unlock() {
        let mut state = UnlockStateMachine::new();
        assert!(state.notice_suppressed_playback());
        assert!(!state.notice_suppressed_playback());
    }

    #[test]
    fn a_pending_resume_does_not_block_the_next_gestures() {
        let mut state = UnlockStateMachine::new();
        assert!(state.request_resume());
        assert!(state.request_resume());
        assert_eq!(state.state, UnlockState::ResumePending);
    }

    #[test]
    fn a_late_failure_does_not_lock_a_started_context() {
        let mut state = UnlockStateMachine::new();
        assert!(state.request_resume());
        state.context_state_changed(true);
        state.resume_failed();
        assert!(state.is_unlocked());
    }

    #[test]
    fn the_context_state_unlocks_and_a_stop_by_the_browser_locks_again() {
        let mut state = UnlockStateMachine::new();
        state.context_state_changed(true);
        assert!(state.is_unlocked());
        state.context_state_changed(false);
        assert!(!state.is_unlocked());
        assert!(state.request_resume());
    }

    #[test]
    fn a_stopped_context_leaves_a_pending_resume_pending() {
        let mut state = UnlockStateMachine::new();
        assert!(state.request_resume());
        state.context_state_changed(false);
        assert_eq!(state.state, UnlockState::ResumePending);
    }

    #[test]
    fn failed_resume_uses_deterministic_cooldown() {
        let mut state = UnlockStateMachine::new();
        assert!(state.request_resume());
        state.resume_failed();
        assert!(!state.request_resume());
        assert!(!state.request_resume());
        assert!(state.request_resume());
        assert_eq!(state.state, UnlockState::ResumePending);
    }

    #[test]
    fn successful_resume_opens_gate() {
        let mut state = UnlockStateMachine::new();
        assert!(!state.is_unlocked());
        assert!(state.request_resume());
        state.context_state_changed(true);
        assert!(state.is_unlocked());
        assert!(!state.request_resume());
    }
}
