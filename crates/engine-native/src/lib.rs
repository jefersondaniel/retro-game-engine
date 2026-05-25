use engine_core::Game;

pub fn run<G: Game>() -> anyhow::Result<()> {
    let _ = std::any::type_name::<G>();
    anyhow::bail!("engine-native host runner is not implemented in plan 0001")
}
