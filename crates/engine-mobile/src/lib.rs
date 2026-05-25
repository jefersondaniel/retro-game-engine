use engine_core::Game;

pub fn run<G: Game>() -> anyhow::Result<()> {
    let _ = std::any::type_name::<G>();
    anyhow::bail!("engine-mobile host runner is not implemented in plan 0001")
}

#[macro_export]
macro_rules! export_app {
    ($game:ty) => {
        #[allow(dead_code)]
        pub fn __engine_mobile_entry() -> ::anyhow::Result<()> {
            $crate::run::<$game>()
        }
    };
}
