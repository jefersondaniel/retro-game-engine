//! Console diagnostics for the wasm host runner.
//!
//! This module keeps browser diagnostics private to `engine-wasm`. Domain
//! modules provide context and call intent-revealing methods here; this file owns
//! message formatting, truncation, flood limiting, and the browser console sink.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use wasm_bindgen::JsValue;

const MAX_MESSAGE_CHARS: usize = 768;
const MAX_RECENT_MESSAGES: usize = 32;
const MAX_WRITES_PER_FRAME: usize = 24;

#[derive(Clone)]
pub(crate) struct Diagnostics {
    limiter: Rc<RefCell<DiagnosticLimiter>>,
}

impl Diagnostics {
    pub(crate) fn new() -> Self {
        Self {
            limiter: Rc::new(RefCell::new(DiagnosticLimiter::default())),
        }
    }

    pub(crate) fn begin_frame(&self) {
        for write in self.limiter.borrow_mut().begin_frame() {
            write_to_console(write);
        }
    }

    pub(crate) fn panic(&self, message: impl std::fmt::Display) {
        self.error(
            DiagnosticKey::Panic,
            format!("engine wasm panic: {message}"),
        );
    }

    pub(crate) fn frame_failed(&self, error: &anyhow::Error) {
        self.error(
            DiagnosticKey::Frame,
            format!("engine wasm frame failed: {error:#}"),
        );
    }

    pub(crate) fn raf_failed(&self, error: &anyhow::Error) {
        self.error(
            DiagnosticKey::AnimationFrame,
            format!("requestAnimationFrame failed: {error:#}"),
        );
    }

    pub(crate) fn window_title_failed(&self, error: &anyhow::Error) {
        self.error(
            DiagnosticKey::HostEffect,
            format!("failed to set window title: {error:#}"),
        );
    }

    pub(crate) fn canvas_size_failed(&self, error: &anyhow::Error) {
        self.error(
            DiagnosticKey::Canvas,
            format!("failed to set canvas presentation size: {error:#}"),
        );
    }

    pub(crate) fn canvas_image_rendering_failed(&self, error: &anyhow::Error) {
        self.error(
            DiagnosticKey::Canvas,
            format!("failed to set the canvas's image-rendering: {error:#}"),
        );
    }

    pub(crate) fn output_clamp_transition(&self, message: impl std::fmt::Display) {
        self.warn(DiagnosticKey::OutputClamp, message.to_string());
    }

    pub(crate) fn host_report_error(&self, message: &str) {
        let message = truncate_message(message);
        self.error(
            DiagnosticKey::HostReport,
            format!("game reported error: {message}"),
        );
    }

    pub(crate) fn webgl_context_lost(&self) {
        self.warn(
            DiagnosticKey::GraphicsContext,
            "WebGL context lost; drawing is paused until the browser restores it.",
        );
    }

    /// A texture upload's check found an error an earlier, unchecked WebGL
    /// call had left: a buffer or region upload, a draw (ADR 0082).
    pub(crate) fn webgl_error_left_by_earlier_call(&self, error: impl std::fmt::Display) {
        self.error(
            DiagnosticKey::GraphicsError,
            format!("a WebGL call failed with GL error {error}; uploads are not checked one by one, so the picture may miss what it drew"),
        );
    }

    pub(crate) fn heap_reserved(&self, reserve: crate::heap::HeapReserve) {
        const MEBIBYTE: f64 = 1024.0 * 1024.0;
        match reserve {
            crate::heap::HeapReserve::NotNeeded => {}
            crate::heap::HeapReserve::Grown {
                from_bytes,
                to_bytes,
            } => self.info(
                DiagnosticKey::Memory,
                format!(
                    "WebAssembly memory reserved at startup: {:.1} MiB to {:.1} MiB",
                    from_bytes as f64 / MEBIBYTE,
                    to_bytes as f64 / MEBIBYTE
                ),
            ),
            crate::heap::HeapReserve::Refused { missing_bytes } => self.warn(
                DiagnosticKey::Memory,
                format!(
                    "the browser refused to reserve {:.1} MiB of WebAssembly memory at startup; it grows as the game loads instead",
                    missing_bytes as f64 / MEBIBYTE
                ),
            ),
        }
    }

    pub(crate) fn webgl_context_restored(&self) {
        self.info(
            DiagnosticKey::GraphicsContext,
            "WebGL context restored; rebuilding GPU resources.",
        );
    }

    pub(crate) fn lifecycle_release(&self, event: &'static str, reset_next_dt: bool) {
        let reset = if reset_next_dt {
            "; next frame dt will reset to zero"
        } else {
            ""
        };
        self.info(
            DiagnosticKey::Lifecycle,
            format!("browser lifecycle event {event}: released held inputs{reset}"),
        );
    }

    pub(crate) fn audio_locked_playback_suppressed(&self) {
        self.warn(
            DiagnosticKey::AudioSuppress,
            "Browser audio is locked until the first click, tap, or key press on the page. Looping sounds requested before then start on unlock; one-shot sounds are dropped.",
        );
    }

    pub(crate) fn audio_resume_requested(&self) {
        self.info(
            DiagnosticKey::AudioUnlock,
            "Web Audio resume requested from browser user gesture.",
        );
    }

    pub(crate) fn audio_resume_succeeded(&self) {
        self.info(DiagnosticKey::AudioUnlock, "Web Audio unlocked.");
    }

    pub(crate) fn audio_resume_failed(&self, error: impl std::fmt::Display) {
        self.error(
            DiagnosticKey::AudioUnlock,
            format!("failed to unlock Web Audio: {error}"),
        );
    }

    pub(crate) fn pcm_stream_failed(&self, error: &anyhow::Error) {
        self.error(
            DiagnosticKey::AudioPlayback,
            format!("failed to schedule PCM stream audio: {error:#}"),
        );
    }

    pub(crate) fn streamed_loop_region_rate_unknown(&self) {
        self.warn(
            DiagnosticKey::AudioPlayback,
            "streamed audio has no known sample rate; a loop region given in frames is placed at the output rate",
        );
    }

    pub(crate) fn streamed_audio_install_failed(&self, sound_id: u64, error: &str) {
        self.error(
            DiagnosticKey::AudioInstall,
            format!("failed to install streamed audio #{sound_id}: {error}"),
        );
    }

    pub(crate) fn web_audio_decode_failed(&self, sound_id: u64, error: &str) {
        self.error(
            DiagnosticKey::AudioInstall,
            format!("failed to decode Web Audio sound #{sound_id}: {error}"),
        );
    }

    pub(crate) fn streamed_blob_revoke_failed(&self, error: impl std::fmt::Debug) {
        self.warn(
            DiagnosticKey::AudioInstall,
            format!("failed to revoke streamed audio Blob URL: {error:?}"),
        );
    }

    pub(crate) fn streamed_audio_resume_failed(&self, error: impl std::fmt::Display) {
        self.error(
            DiagnosticKey::AudioPlayback,
            format!("streamed audio resume failed: {error}"),
        );
    }

    pub(crate) fn asset_fetch_failed(&self, message: impl std::fmt::Display) {
        self.error(DiagnosticKey::AssetFetch, message.to_string());
    }

    pub(crate) fn asset_decode_failed(&self, message: impl std::fmt::Display) {
        self.error(DiagnosticKey::AssetDecode, message.to_string());
    }

    pub(crate) fn slow_asset_decode(&self, message: impl std::fmt::Display) {
        self.warn(DiagnosticKey::AssetDecode, message.to_string());
    }

    pub(crate) fn load_completion_delivery_failed(&self, error: impl std::fmt::Display) {
        self.error(
            DiagnosticKey::AssetCompletion,
            format!("failed to deliver asset load completion: {error}"),
        );
    }

    pub(crate) fn workers_run_inline(&self, reason: &str) {
        self.warn(
            DiagnosticKey::Workers,
            format!("engine workers run on the main thread because Web Workers are unavailable: {reason}"),
        );
    }

    pub(crate) fn shell_init_failed(message: &str) {
        write_to_console(ConsoleWrite {
            level: ConsoleLevel::Error,
            message: truncate_message(message),
        });
    }

    fn error(&self, key: DiagnosticKey, message: impl Into<String>) {
        self.record(ConsoleLevel::Error, key, message.into());
    }

    fn warn(&self, key: DiagnosticKey, message: impl Into<String>) {
        self.record(ConsoleLevel::Warn, key, message.into());
    }

    fn info(&self, key: DiagnosticKey, message: impl Into<String>) {
        self.record(ConsoleLevel::Info, key, message.into());
    }

    fn record(&self, level: ConsoleLevel, key: DiagnosticKey, message: String) {
        let write = self.limiter.borrow_mut().record(level, key, message);
        if let Some(write) = write {
            write_to_console(write);
        }
    }
}

impl Default for Diagnostics {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConsoleLevel {
    Error,
    Warn,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiagnosticKey {
    Panic,
    Frame,
    AnimationFrame,
    HostEffect,
    HostReport,
    Canvas,
    OutputClamp,
    GraphicsContext,
    GraphicsError,
    Lifecycle,
    Memory,
    AudioSuppress,
    AudioUnlock,
    AudioPlayback,
    AudioInstall,
    AssetFetch,
    AssetDecode,
    AssetCompletion,
    Workers,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ConsoleWrite {
    level: ConsoleLevel,
    message: String,
}

#[derive(Default)]
struct DiagnosticLimiter {
    writes_this_frame: usize,
    suppressed_since_last_frame: usize,
    recent: VecDeque<RecentDiagnostic>,
}

impl DiagnosticLimiter {
    fn begin_frame(&mut self) -> Vec<ConsoleWrite> {
        self.writes_this_frame = 0;
        if self.suppressed_since_last_frame == 0 {
            return Vec::new();
        }
        let suppressed = std::mem::take(&mut self.suppressed_since_last_frame);
        self.writes_this_frame = 1;
        vec![ConsoleWrite {
            level: ConsoleLevel::Warn,
            message: format!("suppressed {suppressed} additional wasm diagnostics"),
        }]
    }

    fn record(
        &mut self,
        level: ConsoleLevel,
        key: DiagnosticKey,
        message: String,
    ) -> Option<ConsoleWrite> {
        let message = truncate_message(&message);
        if self.is_recent_duplicate(key, &message) {
            self.suppressed_since_last_frame += 1;
            return None;
        }
        if self.writes_this_frame >= MAX_WRITES_PER_FRAME {
            self.suppressed_since_last_frame += 1;
            return None;
        }
        self.writes_this_frame += 1;
        self.push_recent(key, message.clone());
        Some(ConsoleWrite { level, message })
    }

    fn is_recent_duplicate(&self, key: DiagnosticKey, message: &str) -> bool {
        self.recent
            .iter()
            .any(|recent| recent.key == key && recent.message == message)
    }

    fn push_recent(&mut self, key: DiagnosticKey, message: String) {
        if self.recent.len() == MAX_RECENT_MESSAGES {
            self.recent.pop_front();
        }
        self.recent.push_back(RecentDiagnostic { key, message });
    }
}

struct RecentDiagnostic {
    key: DiagnosticKey,
    message: String,
}

fn truncate_message(message: &str) -> String {
    let mut chars = message.chars();
    let truncated = chars.by_ref().take(MAX_MESSAGE_CHARS).collect::<String>();
    if chars.next().is_some() {
        format!("{truncated}...<truncated>")
    } else {
        truncated
    }
}

fn write_to_console(write: ConsoleWrite) {
    let value = JsValue::from_str(&write.message);
    match write.level {
        ConsoleLevel::Error => web_sys::console::error_1(&value),
        ConsoleLevel::Warn => web_sys::console::warn_1(&value),
        ConsoleLevel::Info => web_sys::console::info_1(&value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncates_before_console_write() {
        let message = "x".repeat(MAX_MESSAGE_CHARS + 10);
        let truncated = truncate_message(&message);
        assert!(truncated.ends_with("...<truncated>"));
        assert_eq!(
            truncated
                .chars()
                .take(MAX_MESSAGE_CHARS)
                .collect::<String>(),
            "x".repeat(MAX_MESSAGE_CHARS)
        );
    }

    #[test]
    fn suppresses_recent_duplicate_messages() {
        let mut limiter = DiagnosticLimiter::default();
        assert!(limiter
            .record(
                ConsoleLevel::Error,
                DiagnosticKey::HostReport,
                "same".into()
            )
            .is_some());
        assert!(limiter
            .record(
                ConsoleLevel::Error,
                DiagnosticKey::HostReport,
                "same".into()
            )
            .is_none());
        assert_eq!(limiter.suppressed_since_last_frame, 1);
    }

    #[test]
    fn bounds_many_unique_messages_per_frame() {
        let mut limiter = DiagnosticLimiter::default();
        for index in 0..(MAX_WRITES_PER_FRAME + 50) {
            let _ = limiter.record(
                ConsoleLevel::Error,
                DiagnosticKey::HostReport,
                format!("unique {index}"),
            );
        }
        assert_eq!(limiter.writes_this_frame, MAX_WRITES_PER_FRAME);
        assert_eq!(limiter.suppressed_since_last_frame, 50);
        assert!(limiter.recent.len() <= MAX_RECENT_MESSAGES);
    }

    #[test]
    fn reports_suppressed_summary_on_next_frame() {
        let mut limiter = DiagnosticLimiter::default();
        for index in 0..(MAX_WRITES_PER_FRAME + 1) {
            let _ = limiter.record(
                ConsoleLevel::Error,
                DiagnosticKey::AssetFetch,
                format!("asset {index}"),
            );
        }
        let writes = limiter.begin_frame();
        assert_eq!(writes.len(), 1);
        assert!(writes[0].message.contains("suppressed 1 additional"));
        assert_eq!(limiter.suppressed_since_last_frame, 0);
    }

    #[test]
    fn suppression_summary_does_not_suppress_itself() {
        let mut limiter = DiagnosticLimiter::default();
        let _ = limiter.record(
            ConsoleLevel::Error,
            DiagnosticKey::AssetFetch,
            "same".into(),
        );
        let _ = limiter.record(
            ConsoleLevel::Error,
            DiagnosticKey::AssetFetch,
            "same".into(),
        );
        let first_summary = limiter.begin_frame();
        assert_eq!(first_summary.len(), 1);

        let _ = limiter.record(
            ConsoleLevel::Error,
            DiagnosticKey::AssetFetch,
            "same".into(),
        );
        let second_summary = limiter.begin_frame();
        assert_eq!(second_summary.len(), 1);
        assert_eq!(limiter.suppressed_since_last_frame, 0);

        let idle = limiter.begin_frame();
        assert!(idle.is_empty());
        assert_eq!(limiter.suppressed_since_last_frame, 0);
    }
}
