//! Android: `FLAG_KEEP_SCREEN_ON` on the activity's window.
//!
//! The flag needs no permission, stays on the window across pause and resume,
//! and only counts while the window is visible, so the app holds nothing in
//! the background. Nothing clears it on exit: the window goes away with the
//! activity.
//!
//! `AndroidApp::set_window_flags` must not be called from here. It takes the
//! app's lock to write, and winit runs the game's frame inside
//! `AndroidApp::poll_events`, which holds that lock to read, so the game thread
//! would wait for itself forever. So this posts to the activity's main thread,
//! which window changes need anyway, and calls `Window` through JNI there.

use std::ffi::CStr;

use jni_sys::{jint, jobject, jvalue, JNIEnv, JavaVM, JNI_OK, JNI_VERSION_1_6};

use crate::app::android::android_app;

/// `android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON`.
const FLAG_KEEP_SCREEN_ON: jint = 0x80;

pub(super) struct ScreenIdle;

impl ScreenIdle {
    pub(super) fn new(_game_title: &str) -> Self {
        Self
    }

    pub(super) fn set(&mut self, on: bool) {
        let app = android_app();
        // As addresses, to cross threads: the VM and the activity's global
        // reference both outlive the activity's main thread.
        let vm = app.vm_as_ptr() as usize;
        let activity = app.activity_as_ptr() as usize;
        app.run_on_java_main_thread(Box::new(move || {
            // SAFETY: see above, and this runs on the activity's main thread,
            // which the VM has already attached.
            if let Err(error) =
                unsafe { set_window_flag(vm as *mut JavaVM, activity as jobject, on) }
            {
                engine_core::log::warn!("could not change whether the screen stays on: {error}");
            }
        }));
    }
}

/// `activity.getWindow().addFlags(FLAG_KEEP_SCREEN_ON)`, or `clearFlags` when not
/// `on`.
unsafe fn set_window_flag(vm: *mut JavaVM, activity: jobject, on: bool) -> Result<(), String> {
    let get_env = (**vm).GetEnv.ok_or("JavaVM has no GetEnv")?;
    let mut env: *mut std::ffi::c_void = std::ptr::null_mut();
    if get_env(vm, &mut env, JNI_VERSION_1_6) != JNI_OK {
        return Err("the activity's main thread has no JNI environment".to_owned());
    }
    let env: *mut JNIEnv = env.cast();
    let result = call_window(env, activity, on);
    let functions = &**env;
    if let (Some(occurred), Some(clear)) = (functions.ExceptionCheck, functions.ExceptionClear) {
        if occurred(env) != 0 {
            clear(env);
            return Err("Window refused the keep-screen-on flag".to_owned());
        }
    }
    result
}

unsafe fn call_window(env: *mut JNIEnv, activity: jobject, on: bool) -> Result<(), String> {
    let functions = &**env;
    let class_of = functions
        .GetObjectClass
        .ok_or("JNI has no GetObjectClass")?;
    let method = functions.GetMethodID.ok_or("JNI has no GetMethodID")?;
    let call_object = functions
        .CallObjectMethodA
        .ok_or("JNI has no CallObjectMethodA")?;
    let call_void = functions
        .CallVoidMethodA
        .ok_or("JNI has no CallVoidMethodA")?;
    let delete_local = functions
        .DeleteLocalRef
        .ok_or("JNI has no DeleteLocalRef")?;
    let named = |name: &CStr, signature: &CStr, object: jobject| {
        let class = class_of(env, object);
        if class.is_null() {
            return std::ptr::null_mut();
        }
        let id = method(env, class, name.as_ptr(), signature.as_ptr());
        delete_local(env, class);
        id
    };
    let get_window = named(c"getWindow", c"()Landroid/view/Window;", activity);
    if get_window.is_null() {
        return Err("the activity has no getWindow".to_owned());
    }
    let window = call_object(env, activity, get_window, std::ptr::null());
    if window.is_null() {
        return Err("the activity has no window".to_owned());
    }
    let name = if on { c"addFlags" } else { c"clearFlags" };
    let set_flag = named(name, c"(I)V", window);
    if !set_flag.is_null() {
        let flag = jvalue {
            i: FLAG_KEEP_SCREEN_ON,
        };
        call_void(env, window, set_flag, &flag);
    }
    delete_local(env, window);
    if set_flag.is_null() {
        return Err("Window has no way to set its flags".to_owned());
    }
    Ok(())
}
