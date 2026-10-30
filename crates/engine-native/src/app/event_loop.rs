//! Native event-loop construction policy.
//!
//! Winit owns platform event-loop creation, but the native host runner chooses
//! the Linux display backend before startup so dual Wayland/X11 sessions use
//! the backend that can reliably deliver drawable frames for the GL runtime.
//! On Android the loop is bound to the activity that `android_main` received.

use winit::event_loop::{EventLoop, EventLoopBuilder};

use super::diagnostics::display_startup_hint;

pub(crate) fn create_event_loop() -> anyhow::Result<EventLoop<()>> {
    let mut builder = EventLoop::builder();
    configure_platform_backend(&mut builder);
    builder.build().map_err(|error| {
        anyhow::anyhow!(
            "native desktop event loop creation failed: {error}. {}",
            display_startup_hint()
        )
    })
}

#[cfg(target_os = "linux")]
fn configure_platform_backend(builder: &mut EventLoopBuilder<()>) {
    use winit::platform::x11::EventLoopBuilderExtX11;

    if should_prefer_x11_backend(
        std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
        std::env::var("WAYLAND_SOCKET").ok().as_deref(),
        std::env::var("DISPLAY").ok().as_deref(),
    ) {
        builder.with_x11();
    }
}

#[cfg(target_os = "android")]
fn configure_platform_backend(builder: &mut EventLoopBuilder<()>) {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    builder.with_android_app(super::android::android_app().clone());
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn configure_platform_backend(_builder: &mut EventLoopBuilder<()>) {}

#[cfg(target_os = "linux")]
fn should_prefer_x11_backend(
    wayland_display: Option<&str>,
    wayland_socket: Option<&str>,
    display: Option<&str>,
) -> bool {
    let has_wayland = env_is_set(wayland_display) || env_is_set(wayland_socket);
    let has_x11 = env_is_set(display);
    has_wayland && has_x11
}

#[cfg(target_os = "linux")]
fn env_is_set(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_dual_display_sessions_prefer_x11() {
        assert!(should_prefer_x11_backend(
            Some("wayland-0"),
            None,
            Some(":0")
        ));
        assert!(should_prefer_x11_backend(None, Some("17"), Some(":0")));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_single_backend_sessions_keep_winit_default() {
        assert!(!should_prefer_x11_backend(Some("wayland-0"), None, None));
        assert!(!should_prefer_x11_backend(None, None, Some(":0")));
        assert!(!should_prefer_x11_backend(Some(""), None, Some(":0")));
    }
}
