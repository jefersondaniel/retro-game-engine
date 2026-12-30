//! Which finger on the front panel is the pointer.

use engine_core::Vec2;

/// The finger that is the pointer, among those on the panel: the first to
/// land, until it lifts. Fingers already down never take over from it, and one
/// that landed outside the scene never presses.
#[derive(Default)]
pub(crate) struct Fingers {
    pointer: Option<Finger>,
    /// Fingers that were down when the pointer was chosen or last seen.
    known: Vec<u8>,
}

struct Finger {
    id: u8,
    landed_on_scene: bool,
    /// Where it was last seen, if that was on the scene.
    place: Option<Vec2>,
}

impl Fingers {
    /// Take a frame's fingers, as ids and places on the scene (`None` beside
    /// it). Returns the pointer's place and whether it presses. One that
    /// lifted is still there for a frame, so that its release has a place.
    pub(crate) fn follow(&mut self, down: &[(u8, Option<Vec2>)]) -> (Option<Vec2>, bool) {
        let place_of = |id: u8| {
            let found = down.iter().find(|(at, _)| *at == id);
            found.map(|(_, place)| *place)
        };
        if let Some(pointer) = &mut self.pointer {
            let Some(place) = place_of(pointer.id) else {
                let lifted_at = pointer.place;
                self.pointer = None;
                self.known.retain(|id| place_of(*id).is_some());
                return (lifted_at, false);
            };
            pointer.place = place;
        } else {
            let landed = down.iter().find(|(id, _)| !self.known.contains(id));
            self.pointer = landed.map(|&(id, place)| Finger {
                id,
                landed_on_scene: place.is_some(),
                place,
            });
        }
        self.known.clear();
        self.known.extend(down.iter().map(|(id, _)| *id));
        self.pointer.as_ref().map_or((None, false), |pointer| {
            (pointer.place, pointer.landed_on_scene)
        })
    }

    /// Whether the finger that is the pointer is still down.
    pub(crate) fn holds_pointer(&self) -> bool {
        self.pointer.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: Option<Vec2> = Some(Vec2::new(5.0, 5.0));
    const ELSEWHERE: Option<Vec2> = Some(Vec2::new(90.0, 5.0));

    #[test]
    fn a_finger_that_lands_beside_the_scene_never_presses() {
        let mut fingers = Fingers::default();
        assert_eq!(fingers.follow(&[(1, None)]), (None, false));
        assert_eq!(fingers.follow(&[(1, ON)]), (ON, false));
        // One that lands on it stays pressed while it slides off.
        fingers.follow(&[]);
        assert_eq!(fingers.follow(&[(2, ON)]), (ON, true));
        assert_eq!(fingers.follow(&[(2, None)]), (None, true));
        assert_eq!(fingers.follow(&[]), (None, false));
    }

    /// As on a phone: a button that acts on release needs to know where that was.
    #[test]
    fn a_release_has_the_place_where_the_finger_lifted() {
        let mut fingers = Fingers::default();
        fingers.follow(&[(1, ON)]);
        assert_eq!(fingers.follow(&[(1, ELSEWHERE)]), (ELSEWHERE, true));
        assert_eq!(fingers.follow(&[]), (ELSEWHERE, false));
        assert_eq!(fingers.follow(&[]), (None, false));
    }

    #[test]
    fn another_finger_never_takes_over_a_drag() {
        let mut fingers = Fingers::default();
        assert_eq!(fingers.follow(&[(1, ON)]), (ON, true));
        assert_eq!(fingers.follow(&[(1, ON), (2, ELSEWHERE)]), (ON, true));
        assert_eq!(fingers.follow(&[(2, ELSEWHERE)]), (ON, false));
        assert_eq!(fingers.follow(&[(2, ELSEWHERE)]), (None, false));
        assert_eq!(fingers.follow(&[(2, ELSEWHERE), (3, ON)]), (ON, true));
    }

    #[test]
    fn a_quick_second_tap_is_a_release_and_a_press() {
        let mut fingers = Fingers::default();
        assert_eq!(fingers.follow(&[(1, ON)]), (ON, true));
        assert_eq!(fingers.follow(&[(2, ELSEWHERE)]), (ON, false));
        assert_eq!(fingers.follow(&[(2, ELSEWHERE)]), (ELSEWHERE, true));
    }
}
