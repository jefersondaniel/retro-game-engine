//! Native pointer state and viewport projection.
//!
//! Winit pointer coordinates are physical client coordinates. This module keeps
//! that host detail local and emits the engine's inside-only logical pointer
//! snapshot for the current renderer viewport. On Android and iOS, the first
//! finger down drives the pointer and its primary button until it lifts; other
//! fingers are ignored (multi-touch is backlog work). Desktop touchscreens
//! keep the mouse path, because desktop platforms already emulate it.

use engine_core::{
    project_presentation_pointer, vec2, ButtonState, PointerInputSnapshot, PointerProjectionInput,
    PresentationRect, UVec2, Vec2, ViewportConfig,
};
#[cfg(any(target_os = "android", target_os = "ios"))]
use winit::event::TouchPhase;
use winit::event::{ElementState, MouseButton, WindowEvent};

pub(super) struct NativePointerInput {
    current_primary_raw: bool,
    previous_primary: bool,
    primary_start_position: Option<Vec2>,
    primary_started_inside: Option<bool>,
    pointer_position: Option<Vec2>,
    previous_logical_pointer: Option<Vec2>,
    #[cfg(any(target_os = "android", target_os = "ios"))]
    primary_touch: Option<u64>,
    /// A finger has no hover: after a lift, the pointer stays at the lift
    /// position for one sample (so the release edge has a position), then
    /// leaves.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    leave_after_sample: bool,
}

impl NativePointerInput {
    pub(super) fn new() -> Self {
        Self {
            current_primary_raw: false,
            previous_primary: false,
            primary_start_position: None,
            primary_started_inside: None,
            pointer_position: None,
            previous_logical_pointer: None,
            #[cfg(any(target_os = "android", target_os = "ios"))]
            primary_touch: None,
            #[cfg(any(target_os = "android", target_os = "ios"))]
            leave_after_sample: false,
        }
    }

    pub(super) fn handle_window_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer_position = Some(vec2(position.x as f32, position.y as f32));
            }
            WindowEvent::CursorLeft { .. } => {
                self.pointer_position = None;
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => match state {
                ElementState::Pressed => {
                    if !self.current_primary_raw {
                        self.primary_start_position = self.pointer_position;
                        self.primary_started_inside = None;
                    }
                    self.current_primary_raw = true;
                }
                ElementState::Released => {
                    self.current_primary_raw = false;
                    self.primary_start_position = None;
                    self.primary_started_inside = None;
                }
            },
            #[cfg(any(target_os = "android", target_os = "ios"))]
            WindowEvent::Touch(touch) => self.touch(
                touch.phase,
                touch.id,
                touch.location.x as f32,
                touch.location.y as f32,
            ),
            WindowEvent::Focused(false) => {
                self.current_primary_raw = false;
                self.primary_start_position = None;
                self.primary_started_inside = None;
                self.pointer_position = None;
                #[cfg(any(target_os = "android", target_os = "ios"))]
                {
                    self.primary_touch = None;
                }
            }
            _ => {}
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(super) fn touch(&mut self, phase: TouchPhase, id: u64, x: f32, y: f32) {
        let position = vec2(x, y);
        match phase {
            TouchPhase::Started if self.primary_touch.is_none() => {
                self.primary_touch = Some(id);
                self.leave_after_sample = false;
                self.pointer_position = Some(position);
                self.primary_start_position = Some(position);
                self.primary_started_inside = None;
                self.current_primary_raw = true;
            }
            TouchPhase::Moved if self.primary_touch == Some(id) => {
                self.pointer_position = Some(position);
            }
            TouchPhase::Ended | TouchPhase::Cancelled if self.primary_touch == Some(id) => {
                self.primary_touch = None;
                self.leave_after_sample = true;
                self.pointer_position = Some(position);
                self.current_primary_raw = false;
                self.primary_start_position = None;
                self.primary_started_inside = None;
            }
            _ => {}
        }
    }

    pub(super) fn sample(
        &mut self,
        viewport: ViewportConfig,
        physical_output_size: UVec2,
    ) -> PointerInputSnapshot {
        let logical_pointer = self.pointer_position.and_then(|presentation_position| {
            project_pointer_position(presentation_position, viewport, physical_output_size)
        });
        if self.current_primary_raw && self.primary_started_inside.is_none() {
            self.primary_started_inside = Some(
                self.primary_start_position
                    .and_then(|presentation_position| {
                        project_pointer_position(
                            presentation_position,
                            viewport,
                            physical_output_size,
                        )
                    })
                    .is_some(),
            );
        }
        let current_primary = self.current_primary_raw && self.primary_started_inside == Some(true);
        let delta = match (self.previous_logical_pointer, logical_pointer) {
            (Some(previous), Some(current)) => current - previous,
            _ => engine_core::Vec2::ZERO,
        };
        let snapshot = PointerInputSnapshot::from_state_for_host(
            logical_pointer.is_some(),
            logical_pointer,
            delta,
            ButtonState::from_down_transition(self.previous_primary, current_primary),
        );
        self.previous_primary = current_primary;
        self.previous_logical_pointer = logical_pointer;
        #[cfg(any(target_os = "android", target_os = "ios"))]
        if std::mem::take(&mut self.leave_after_sample) {
            self.pointer_position = None;
        }
        snapshot
    }
}

fn project_pointer_position(
    presentation_position: Vec2,
    viewport: ViewportConfig,
    physical_output_size: UVec2,
) -> Option<Vec2> {
    project_presentation_pointer(PointerProjectionInput {
        presentation_position,
        presentation_rect: PresentationRect {
            origin_presentation: vec2(0.0, 0.0),
            size_presentation: physical_output_size.as_vec2(),
        },
        physical_output_size,
        viewport,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::uvec2;

    #[test]
    fn press_started_in_bar_is_suppressed_until_release() {
        let mut pointer = NativePointerInput::new();
        let viewport = ViewportConfig::letterbox(uvec2(320, 240));
        let output = uvec2(640, 240);

        pointer.pointer_position = Some(vec2(80.0, 120.0));
        pointer.current_primary_raw = true;
        pointer.primary_start_position = pointer.pointer_position;
        let bar_press = pointer.sample(viewport, output);
        assert!(!bar_press.is_inside());
        assert!(!bar_press.primary().is_down());
        assert!(!bar_press.primary().pressed());

        pointer.pointer_position = Some(vec2(200.0, 120.0));
        let moved_into_content = pointer.sample(viewport, output);
        assert!(moved_into_content.is_inside());
        assert_eq!(moved_into_content.position(), Some(vec2(40.0, 120.0)));
        assert!(!moved_into_content.primary().is_down());
        assert!(!moved_into_content.primary().pressed());

        pointer.current_primary_raw = false;
        pointer.primary_started_inside = None;
        pointer.primary_start_position = None;
        let released = pointer.sample(viewport, output);
        assert!(!released.primary().released());
    }

    #[test]
    fn content_started_press_releases_after_dragging_into_bar() {
        let mut pointer = NativePointerInput::new();
        let viewport = ViewportConfig::letterbox(uvec2(320, 240));
        let output = uvec2(640, 240);

        pointer.pointer_position = Some(vec2(200.0, 120.0));
        pointer.current_primary_raw = true;
        pointer.primary_start_position = pointer.pointer_position;
        let pressed = pointer.sample(viewport, output);
        assert!(pressed.is_inside());
        assert_eq!(pressed.position(), Some(vec2(40.0, 120.0)));
        assert!(pressed.primary().pressed());

        pointer.pointer_position = Some(vec2(80.0, 120.0));
        let dragged_to_bar = pointer.sample(viewport, output);
        assert!(!dragged_to_bar.is_inside());
        assert_eq!(dragged_to_bar.position(), None);
        assert_eq!(dragged_to_bar.delta(), Vec2::ZERO);
        assert!(dragged_to_bar.primary().is_down());

        pointer.current_primary_raw = false;
        pointer.primary_started_inside = None;
        pointer.primary_start_position = None;
        let released = pointer.sample(viewport, output);
        assert!(!released.is_inside());
        assert!(released.primary().released());
    }
}
