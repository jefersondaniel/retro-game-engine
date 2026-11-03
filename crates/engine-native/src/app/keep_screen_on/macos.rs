//! macOS: an IOKit power assertion against idle display sleep.
//!
//! The system releases the assertion when the process ends, and
//! `pmset -g assertions` lists it under the game's title. IOKit and
//! CoreFoundation are system frameworks, so this needs no crate.

use std::ffi::c_void;

type CFStringRef = *const c_void;

// CFStringBuiltInEncodings.kCFStringEncodingUTF8.
const UTF8: u32 = 0x0800_0100;
// IOPMLib.h: kIOPMAssertionLevelOn.
const ASSERTION_LEVEL_ON: u32 = 255;
// IOPMLib.h: the value of kIOPMAssertPreventUserIdleDisplaySleep.
const PREVENT_IDLE_DISPLAY_SLEEP: &str = "PreventUserIdleDisplaySleep";

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithBytes(
        allocator: *const c_void,
        bytes: *const u8,
        length: isize,
        encoding: u32,
        is_external_representation: u8,
    ) -> CFStringRef;
    fn CFRelease(object: *const c_void);
}

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOPMAssertionCreateWithName(
        assertion_type: CFStringRef,
        level: u32,
        name: CFStringRef,
        id: *mut u32,
    ) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
}

pub(super) struct ScreenIdle {
    name: String,
    assertion: Option<u32>,
}

impl ScreenIdle {
    pub(super) fn new(game_title: &str) -> Self {
        Self {
            name: game_title.to_owned(),
            assertion: None,
        }
    }

    pub(super) fn set(&mut self, on: bool) {
        if on {
            self.acquire();
        } else {
            self.release();
        }
    }

    fn acquire(&mut self) {
        let mut id = 0;
        // SAFETY: both strings are live for the call, `id` outlives it, and
        // IOKit copies what it keeps. A null string only fails the call.
        let status = unsafe {
            let assertion_type = cf_string(PREVENT_IDLE_DISPLAY_SLEEP);
            let name = cf_string(&self.name);
            let status =
                IOPMAssertionCreateWithName(assertion_type, ASSERTION_LEVEL_ON, name, &mut id);
            release_cf_string(name);
            release_cf_string(assertion_type);
            status
        };
        if status == 0 {
            self.assertion = Some(id);
        } else {
            engine_core::log::warn!(
                "could not keep the screen on: IOPMAssertionCreateWithName returned {status:#x}"
            );
        }
    }

    fn release(&mut self) {
        if let Some(id) = self.assertion.take() {
            // SAFETY: `id` came from IOPMAssertionCreateWithName and `take`
            // guarantees it is released once.
            unsafe { IOPMAssertionRelease(id) };
        }
    }
}

impl Drop for ScreenIdle {
    fn drop(&mut self) {
        self.release();
    }
}

/// # Safety
/// The result is owned by the caller, who passes it to `release_cf_string`.
unsafe fn cf_string(text: &str) -> CFStringRef {
    CFStringCreateWithBytes(
        std::ptr::null(),
        text.as_ptr(),
        text.len() as isize,
        UTF8,
        0,
    )
}

/// # Safety
/// `string` came from `cf_string` and is not used afterwards.
unsafe fn release_cf_string(string: CFStringRef) {
    if !string.is_null() {
        CFRelease(string);
    }
}
