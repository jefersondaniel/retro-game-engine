//! What the game's window opens with: its title, size and icon.
//!
//! The OpenGL window (`gl/context.rs`) and the CPU renderer's (`soft.rs`)
//! both start from [`WindowInit::attributes`], so they open alike.

use engine_core::{UVec2, WindowIcon};
#[cfg(not(target_os = "ios"))]
use winit::{dpi::LogicalSize, window::WindowAttributes};

// An iOS window fills the screen, so its host reads the title only.
#[cfg_attr(target_os = "ios", allow(dead_code))]
#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowInit<'a> {
    pub(crate) title: &'a str,
    /// Logical points, not pixels: on a 2x (Retina) display a 640x360 game
    /// gets a 640x360-point window backed by 1280x720 pixels, the same
    /// on-screen size as on a 1x display. The surface stays physical, so the
    /// renderer uses every pixel.
    pub(crate) size: UVec2,
    pub(crate) icon: Option<WindowIcon>,
}

#[cfg(not(target_os = "ios"))]
impl WindowInit<'_> {
    pub(crate) fn attributes(&self) -> WindowAttributes {
        let attributes = WindowAttributes::default()
            .with_title(self.title)
            .with_inner_size(LogicalSize::new(self.size.x.max(1), self.size.y.max(1)));
        match self.icon {
            Some(icon) => with_icon(attributes, icon),
            None => attributes,
        }
    }
}

/// An app's icon comes from its package there, and winit takes none for the
/// window (ADR 0104).
#[cfg(any(target_os = "android", target_os = "macos"))]
fn with_icon(attributes: WindowAttributes, _icon: WindowIcon) -> WindowAttributes {
    attributes
}

/// The largest icon given to the system. X11 takes the picture in one request,
/// and refuses to open the window when that is over its limit.
#[cfg(not(any(target_os = "android", target_os = "ios", target_os = "macos")))]
const LARGEST_SIDE: u32 = 256;

/// A bad icon costs the window its icon, not the game its start.
#[cfg(not(any(target_os = "android", target_os = "ios", target_os = "macos")))]
fn with_icon(attributes: WindowAttributes, icon: WindowIcon) -> WindowAttributes {
    let dressed = icon
        .decode()
        .and_then(|image| image.shrunk_to_fit(LARGEST_SIDE, engine_core::ShrinkFilter::Average))
        .and_then(|image| dressed(&attributes, &image));
    match dressed {
        Ok(attributes) => attributes,
        Err(error) => {
            engine_core::log::warn!("the window has no icon: {error:#}");
            attributes
        }
    }
}

/// Windows takes one icon for the title bar and another for the taskbar and
/// for switching windows. The title bar's is small, so it gets a picture
/// shrunk smoothly to about its size.
#[cfg(windows)]
fn dressed(
    attributes: &WindowAttributes,
    image: &engine_core::ImageData,
) -> anyhow::Result<WindowAttributes> {
    use winit::platform::windows::WindowAttributesExtWindows;
    const TITLE_BAR_SIDE: u32 = 32;
    let small = image.shrunk_to_fit(TITLE_BAR_SIDE, engine_core::ShrinkFilter::Average)?;
    Ok(attributes
        .clone()
        .with_window_icon(Some(window_icon(&small)?))
        .with_taskbar_icon(Some(window_icon(image)?)))
}

/// X11 window managers take one picture and scale it. Wayland has no such
/// request in winit: compositors look the icon up in the app's desktop file.
#[cfg(not(any(windows, target_os = "android", target_os = "ios", target_os = "macos")))]
fn dressed(
    attributes: &WindowAttributes,
    image: &engine_core::ImageData,
) -> anyhow::Result<WindowAttributes> {
    Ok(attributes
        .clone()
        .with_window_icon(Some(window_icon(image)?)))
}

#[cfg(not(any(target_os = "android", target_os = "ios", target_os = "macos")))]
fn window_icon(image: &engine_core::ImageData) -> anyhow::Result<winit::window::Icon> {
    let (width, height) = image.dimensions();
    Ok(winit::window::Icon::from_rgba(
        image.pixels().to_vec(),
        width,
        height,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(icon: Option<WindowIcon>) -> WindowAttributes {
        WindowInit {
            title: "A game",
            size: UVec2::new(320, 0),
            icon,
        }
        .attributes()
    }

    #[test]
    fn the_window_opens_with_the_games_title_and_a_size_it_can_have() {
        let attributes = window(None);
        assert_eq!(attributes.title, "A game");
        assert_eq!(
            attributes.inner_size,
            Some(LogicalSize::new(320u32, 1u32).into())
        );
        assert!(attributes.window_icon.is_none());
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_good_icon_is_the_windows_and_a_bad_one_is_left_out() {
        const PNG: &[u8] = include_bytes!("../../tests/window-icon.png");
        assert!(window(Some(WindowIcon::png(PNG))).window_icon.is_some());
        let attributes = window(Some(WindowIcon::png(b"not a picture")));
        assert!(attributes.window_icon.is_none());
        assert_eq!(attributes.title, "A game");
    }
}
