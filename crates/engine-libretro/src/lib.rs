use engine_core::Game;

pub fn run<G: Game>() -> anyhow::Result<()> {
    let _ = std::any::type_name::<G>();
    anyhow::bail!("engine-libretro host runner is not implemented in plan 0001")
}

#[macro_export]
macro_rules! export_core {
    ($game:ty) => {
        // Provisional compile seam for plan 0001. The real libretro host runner
        // should use libretro-core-rs instead of handwritten C-ABI exports.
        #[no_mangle]
        pub extern "C" fn retro_init() {
            let _ = ::core::any::type_name::<$game>();
        }

        #[no_mangle]
        pub extern "C" fn retro_deinit() {}

        #[no_mangle]
        pub extern "C" fn retro_run() {}

        #[no_mangle]
        pub extern "C" fn retro_api_version() -> ::core::ffi::c_uint {
            1
        }
    };
}
