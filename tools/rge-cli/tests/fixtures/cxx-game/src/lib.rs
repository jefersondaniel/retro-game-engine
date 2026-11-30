//! The fixture's library: one call into the C++ code, so the linker keeps
//! it and its runtime dependency.

extern "C" {
    fn greeting_length() -> std::os::raw::c_ulong;
}

/// The length of the C++ greeting.
#[no_mangle]
pub extern "C" fn cxx_game_greeting_length() -> u64 {
    // SAFETY: the C++ function takes nothing and only reads a literal.
    u64::from(unsafe { greeting_length() })
}
