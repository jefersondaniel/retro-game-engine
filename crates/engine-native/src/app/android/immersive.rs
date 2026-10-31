//! Sticky immersive mode: the game covers the whole screen, including the
//! area of the status and navigation bars.
//!
//! Android has no manifest or theme switch for hiding the navigation bar
//! before API 30, and the APK has no Java code. Instead, the host asks the
//! activity's decor view for `setSystemUiVisibility` through JNI. View calls
//! must run on the Java main (UI) thread, while the game runs on the
//! `android_main` thread, so the call is posted with
//! `AndroidApp::run_on_java_main_thread`. `setSystemUiVisibility` is deprecated
//! since API 30 but still honored there, which keeps one path for API 22+.
//!
//! Android clears these flags whenever the window loses focus (dialogs, the
//! notification shade, Home), so the runtime re-requests them on resume and
//! whenever the window regains focus. With `IMMERSIVE_STICKY`, a swipe from
//! the screen edge shows the bars briefly and they hide again by themselves.

use std::ffi::{c_void, CStr};

use jni_sys::{jint, jmethodID, jobject, jvalue, JNIEnv, JavaVM, JNI_OK, JNI_VERSION_1_6};
use winit::platform::android::activity::AndroidApp;

// android.view.View.SYSTEM_UI_FLAG_* values.
const LAYOUT_STABLE: jint = 0x0100;
const LAYOUT_HIDE_NAVIGATION: jint = 0x0200;
const LAYOUT_FULLSCREEN: jint = 0x0400;
const HIDE_NAVIGATION: jint = 0x0002;
const FULLSCREEN: jint = 0x0004;
const IMMERSIVE_STICKY: jint = 0x1000;

const IMMERSIVE_FLAGS: jint = LAYOUT_STABLE
    | LAYOUT_HIDE_NAVIGATION
    | LAYOUT_FULLSCREEN
    | HIDE_NAVIGATION
    | FULLSCREEN
    | IMMERSIVE_STICKY;

/// Ask for sticky immersive mode. Returns immediately; the request runs on the
/// UI thread, and a failure is reported to logcat while the game keeps running
/// with the system bars visible.
pub(crate) fn request(app: &AndroidApp) {
    let ui_app = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        // SAFETY: this closure runs on the Java main thread, which is attached
        // to the VM, and both pointers come from the live `AndroidApp`.
        let result = unsafe {
            set_system_ui_visibility(
                ui_app.vm_as_ptr().cast(),
                ui_app.activity_as_ptr().cast(),
                IMMERSIVE_FLAGS,
            )
        };
        if let Err(error) = result {
            eprintln!("android host could not enter immersive full screen: {error}");
        }
    }));
}

/// `activity.getWindow().getDecorView().setSystemUiVisibility(flags)`.
///
/// # Safety
/// Must run on a thread attached to `vm`; `activity` must be a live reference
/// to the `android.app.Activity`.
unsafe fn set_system_ui_visibility(
    vm: *mut JavaVM,
    activity: jobject,
    flags: jint,
) -> Result<(), String> {
    let mut env: *mut c_void = std::ptr::null_mut();
    let get_env = (**vm).GetEnv.ok_or("JavaVM has no GetEnv")?;
    if get_env(vm, &mut env, JNI_VERSION_1_6) != JNI_OK {
        return Err("the UI thread is not attached to the Java VM".to_owned());
    }
    let env: *mut JNIEnv = env.cast();
    let functions = &**env;
    let push_frame = functions
        .PushLocalFrame
        .ok_or("JNI has no PushLocalFrame")?;
    let pop_frame = functions.PopLocalFrame.ok_or("JNI has no PopLocalFrame")?;
    // Every local reference created below is released by the frame pop.
    if push_frame(env, 8) != JNI_OK {
        clear_exception(env);
        return Err("JNI could not reserve local references".to_owned());
    }
    let result = call_set_system_ui_visibility(env, activity, flags);
    pop_frame(env, std::ptr::null_mut());
    result
}

unsafe fn call_set_system_ui_visibility(
    env: *mut JNIEnv,
    activity: jobject,
    flags: jint,
) -> Result<(), String> {
    let functions = &**env;
    let call_object = functions
        .CallObjectMethodA
        .ok_or("JNI has no CallObjectMethodA")?;
    let call_void = functions
        .CallVoidMethodA
        .ok_or("JNI has no CallVoidMethodA")?;
    let no_args = [jvalue { i: 0 }];

    let get_window = method(env, activity, c"getWindow", c"()Landroid/view/Window;")?;
    let window = call_object(env, activity, get_window, no_args.as_ptr());
    check(env, window, "Activity.getWindow")?;

    let get_decor_view = method(env, window, c"getDecorView", c"()Landroid/view/View;")?;
    let decor_view = call_object(env, window, get_decor_view, no_args.as_ptr());
    check(env, decor_view, "Window.getDecorView")?;

    let set_visibility = method(env, decor_view, c"setSystemUiVisibility", c"(I)V")?;
    call_void(
        env,
        decor_view,
        set_visibility,
        [jvalue { i: flags }].as_ptr(),
    );
    if take_exception(env) {
        return Err("View.setSystemUiVisibility threw".to_owned());
    }
    Ok(())
}

/// Look up an instance method on the runtime class of `object`.
unsafe fn method(
    env: *mut JNIEnv,
    object: jobject,
    name: &CStr,
    signature: &CStr,
) -> Result<jmethodID, String> {
    let functions = &**env;
    let get_class = functions
        .GetObjectClass
        .ok_or("JNI has no GetObjectClass")?;
    let get_method = functions.GetMethodID.ok_or("JNI has no GetMethodID")?;
    let class = get_class(env, object);
    let id = get_method(env, class, name.as_ptr(), signature.as_ptr());
    if id.is_null() || take_exception(env) {
        return Err(format!("method {name:?} {signature:?} not found"));
    }
    Ok(id)
}

unsafe fn check(env: *mut JNIEnv, value: jobject, call: &str) -> Result<(), String> {
    if take_exception(env) {
        return Err(format!("{call} threw"));
    }
    if value.is_null() {
        return Err(format!("{call} returned null"));
    }
    Ok(())
}

/// Clear a pending Java exception so it cannot crash the UI thread when this
/// callback returns. Returns whether there was one.
unsafe fn take_exception(env: *mut JNIEnv) -> bool {
    let functions = &**env;
    let pending = functions
        .ExceptionCheck
        .is_some_and(|check| check(env) != 0);
    if pending {
        clear_exception(env);
    }
    pending
}

unsafe fn clear_exception(env: *mut JNIEnv) {
    if let Some(clear) = (**env).ExceptionClear {
        clear(env);
    }
}
