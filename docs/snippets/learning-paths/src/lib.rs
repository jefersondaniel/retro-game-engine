//! Checked tutorial games; feature selection is thin host packaging only.

mod animation;
mod feedback;
mod moving;
mod scene;

pub use animation::SpriteAnimationGame;
pub use feedback::FeedbackGame;
pub use moving::MovingSpriteGame;
pub use scene::SceneOwnershipGame;

// Host selection is packaging; the four Game implementations are always compiled.
#[cfg(any(
    target_arch = "wasm32",
    target_os = "android",
    target_os = "ios",
    feature = "native",
    feature = "libretro"
))]
mod host_entry {
    use super::*;

    #[cfg(all(not(feature = "tutorial-scene"), feature = "tutorial-feedback"))]
    use FeedbackGame as SelectedGame;
    #[cfg(not(any(
        feature = "tutorial-scene",
        feature = "tutorial-feedback",
        feature = "tutorial-animation"
    )))]
    use MovingSpriteGame as SelectedGame;
    #[cfg(feature = "tutorial-scene")]
    use SceneOwnershipGame as SelectedGame;
    #[cfg(all(
        not(feature = "tutorial-scene"),
        not(feature = "tutorial-feedback"),
        feature = "tutorial-animation"
    ))]
    use SpriteAnimationGame as SelectedGame;

    engine::run!(SelectedGame);
}
