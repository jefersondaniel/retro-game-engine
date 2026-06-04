use engine_core::{Game, ViewportConfig};

pub fn run<G: Game>() -> anyhow::Result<()> {
    let config = G::config();
    let _viewport = ViewportConfig {
        size: config.internal_resolution,
        projection: config.projection,
    };
    anyhow::bail!("engine-native host runner is not implemented in plan 0001")
}
