//! Native desktop runtime diagnostics and lifecycle predicates.
//!
//! This module keeps small, testable diagnostic helpers out of the frame-loop
//! coordinator. It owns startup display hints, per-frame host-report limiting,
//! and redraw eligibility checks used by the winit runtime.

use std::any::Any;
use std::thread::JoinHandle;

const MAX_NATIVE_HOST_REPORTS_PER_FRAME: usize = 8;

pub(super) fn display_startup_hint() -> String {
    display_startup_hint_for(
        std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
        std::env::var("DISPLAY").ok().as_deref(),
    )
}

fn display_startup_hint_for(wayland_display: Option<&str>, display: Option<&str>) -> String {
    let wayland = env_value_summary(wayland_display);
    let x11 = env_value_summary(display);
    format!(
        "Run native desktop games inside a graphical desktop session or an automated virtual display; current display environment is WAYLAND_DISPLAY={wayland}, DISPLAY={x11}."
    )
}

fn env_value_summary(value: Option<&str>) -> String {
    match value {
        Some(value) if !value.is_empty() => format!("{value:?}"),
        _ => "unset".to_owned(),
    }
}

#[derive(Debug, PartialEq, Eq)]
#[cfg(test)]
pub(super) struct BoundedHostReports<'a> {
    pub(super) visible: &'a [String],
    pub(super) suppressed: usize,
}

#[cfg(test)]
pub(super) fn bounded_host_reports(reports: &[String]) -> BoundedHostReports<'_> {
    let visible_len = reports.len().min(MAX_NATIVE_HOST_REPORTS_PER_FRAME);
    BoundedHostReports {
        visible: &reports[..visible_len],
        suppressed: reports.len().saturating_sub(visible_len),
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct HostReportLimiter {
    visible: usize,
    suppressed: usize,
}

impl HostReportLimiter {
    pub(super) fn record(&mut self) -> bool {
        if self.visible < MAX_NATIVE_HOST_REPORTS_PER_FRAME {
            self.visible += 1;
            true
        } else {
            self.suppressed += 1;
            false
        }
    }

    pub(super) fn suppressed(&self) -> usize {
        self.suppressed
    }
}

pub(super) fn should_request_redraw(has_error: bool, stopped: bool) -> bool {
    !has_error && !stopped
}

pub(super) fn join_worker_with_warning(worker: JoinHandle<()>) {
    let worker_name = worker
        .thread()
        .name()
        .unwrap_or("unnamed native worker")
        .to_owned();
    if let Err(panic) = worker.join() {
        eprintln!("{}", worker_join_warning(&worker_name, &*panic));
    }
}

fn worker_join_warning(worker_name: &str, panic: &(dyn Any + Send + 'static)) -> String {
    format!(
        "native worker {worker_name:?} panicked during shutdown: {}. \
         Background asset or audio work may have ended early; inspect earlier runtime diagnostics for the original failure.",
        panic_message(panic)
    )
}

fn panic_message(panic: &(dyn Any + Send + 'static)) -> String {
    if let Some(message) = panic.downcast_ref::<&str>() {
        format!("{message:?}")
    } else if let Some(message) = panic.downcast_ref::<String>() {
        format!("{message:?}")
    } else {
        "non-string panic payload".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_startup_hint_reports_missing_display_environment() {
        let hint = display_startup_hint_for(None, None);

        assert!(hint.contains("graphical desktop session"));
        assert!(hint.contains("WAYLAND_DISPLAY=unset"));
        assert!(hint.contains("DISPLAY=unset"));
    }

    #[test]
    fn display_startup_hint_reports_available_display_environment() {
        let hint = display_startup_hint_for(Some("wayland-1"), Some(":99"));

        assert!(hint.contains("WAYLAND_DISPLAY=\"wayland-1\""));
        assert!(hint.contains("DISPLAY=\":99\""));
    }

    #[test]
    fn host_report_bound_keeps_first_reports_and_counts_suppressed() {
        let reports = (0..(MAX_NATIVE_HOST_REPORTS_PER_FRAME + 3))
            .map(|index| format!("report-{index}"))
            .collect::<Vec<_>>();

        let bounded = bounded_host_reports(&reports);

        assert_eq!(
            bounded.visible,
            &reports[..MAX_NATIVE_HOST_REPORTS_PER_FRAME]
        );
        assert_eq!(bounded.suppressed, 3);
    }

    #[test]
    fn host_report_limiter_counts_suppressed_reports_inline() {
        let mut limiter = HostReportLimiter::default();
        let emitted = (0..(MAX_NATIVE_HOST_REPORTS_PER_FRAME + 2))
            .filter(|_| limiter.record())
            .count();

        assert_eq!(emitted, MAX_NATIVE_HOST_REPORTS_PER_FRAME);
        assert_eq!(limiter.suppressed(), 2);
    }

    #[test]
    fn redraw_requests_stop_after_runtime_stops() {
        assert!(should_request_redraw(false, false));
        assert!(!should_request_redraw(false, true));
    }

    #[test]
    fn redraw_requests_stop_after_runtime_errors() {
        assert!(!should_request_redraw(true, false));
        assert!(!should_request_redraw(true, true));
    }

    #[test]
    fn worker_join_warning_names_worker_and_panic_payload() {
        let panic: Box<dyn Any + Send + 'static> = Box::new("mock worker panic");
        let warning = worker_join_warning("engine-native-test-worker", &*panic);

        assert!(warning.contains("engine-native-test-worker"));
        assert!(warning.contains("mock worker panic"));
        assert!(warning.contains("Background asset or audio work"));
    }

    #[test]
    fn worker_join_warning_handles_non_string_payloads() {
        let panic: Box<dyn Any + Send + 'static> = Box::new(42_u32);
        let warning = worker_join_warning("engine-native-test-worker", &*panic);

        assert!(warning.contains("non-string panic payload"));
    }
}
