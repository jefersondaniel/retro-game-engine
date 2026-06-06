//! WebAudio unlock state for the wasm audio backend.
//!
//! Browser audio requires a user gesture before playback is reliable. This
//! module keeps that policy private to the wasm backend: old playback requests
//! are suppressed, resume attempts are bounded, and the pure state machine is
//! unit-testable without WebAudio.

use std::cell::RefCell;
use std::rc::Rc;

use engine_core::BackendStartGate;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::AudioContext;

use crate::diagnostics::Diagnostics;

const FAILED_COOLDOWN_IGNORED_GESTURES: u8 = 2;

#[derive(Clone)]
pub(crate) struct WebAudioUnlock {
    context: AudioContext,
    state: Rc<RefCell<UnlockStateMachine>>,
    diagnostics: Diagnostics,
}

impl WebAudioUnlock {
    pub(crate) fn new(context: AudioContext, diagnostics: Diagnostics) -> Self {
        Self {
            context,
            state: Rc::new(RefCell::new(UnlockStateMachine::new())),
            diagnostics,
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
        let context = self.context.clone();
        let state = Rc::clone(&self.state);
        let diagnostics = self.diagnostics.clone();
        spawn_local(async move {
            match context.resume() {
                Ok(promise) => match JsFuture::from(promise).await {
                    Ok(_) => {
                        state.borrow_mut().resume_succeeded();
                        diagnostics.audio_resume_succeeded();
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
            UnlockState::ResumePending | UnlockState::Unlocked => false,
        }
    }

    fn resume_succeeded(&mut self) {
        self.state = UnlockState::Unlocked;
    }

    fn resume_failed(&mut self) {
        self.state = UnlockState::FailedCooldown {
            ignored_gestures: 0,
        };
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
    fn resume_request_allows_one_pending_attempt() {
        let mut state = UnlockStateMachine::new();
        assert!(state.request_resume());
        assert!(!state.request_resume());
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
        state.resume_succeeded();
        assert!(state.is_unlocked());
        assert!(!state.request_resume());
    }
}
