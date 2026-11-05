//! Asks Android which input devices exist, through `android.view.InputDevice`.
//!
//! The APK has no Java code (ADR 0024), so this can't register an
//! `InputDeviceListener`: an implementation needs a class, and JNI can't define
//! one on Android. Static `InputDevice` methods need no class of ours, and
//! `getDeviceIds` reads a per-process list that Android keeps current over
//! binder, so asking on a slow timer costs a JNI call and a small array.
//!
//! Called only on the `android_main` thread; the class and method ids are
//! looked up once. Decisions about what a device is live in `android_pads.rs`,
//! and rumbling a device's vibrator in `android_rumble.rs`.

use std::ffi::{c_void, CStr};

use jni_sys::{
    jclass, jint, jmethodID, jobject, jvalue, JNIEnv, JavaVM, JNI_EDETACHED, JNI_OK,
    JNI_VERSION_1_6,
};

use super::android_pads::{axis, AxisSet, DeviceInfo};
use crate::app::android::android_app;

/// `android.view.InputDevice.KEYBOARD_TYPE_ALPHABETIC`.
const KEYBOARD_TYPE_ALPHABETIC: jint = 2;

pub(super) struct InputDevices {
    vm: *mut JavaVM,
    /// A global reference, kept for the life of the process.
    class: jclass,
    get_device_ids: jmethodID,
    get_device: jmethodID,
    get_name: jmethodID,
    get_sources: jmethodID,
    get_keyboard_type: jmethodID,
    is_virtual: jmethodID,
    get_motion_range: jmethodID,
    get_vendor_id: jmethodID,
    get_product_id: jmethodID,
    get_vibrator: jmethodID,
    /// `android.os.Vibrator.hasVibrator`.
    has_vibrator: jmethodID,
}

impl InputDevices {
    pub(super) fn new() -> Result<Self, String> {
        let vm: *mut JavaVM = android_app().vm_as_ptr().cast();
        // SAFETY: the pointer comes from the live `AndroidApp`, this runs on the
        // `android_main` thread, and every id is checked before it is stored.
        unsafe {
            let env = env(vm)?;
            let functions = &**env;
            let find_class = functions.FindClass.ok_or("JNI has no FindClass")?;
            let new_global = functions.NewGlobalRef.ok_or("JNI has no NewGlobalRef")?;
            let delete_local = functions
                .DeleteLocalRef
                .ok_or("JNI has no DeleteLocalRef")?;
            let local = find_class(env, c"android/view/InputDevice".as_ptr());
            if local.is_null() {
                clear_exception(env);
                return Err("class android.view.InputDevice not found".to_owned());
            }
            let class = new_global(env, local);
            delete_local(env, local);
            if class.is_null() {
                return Err("JNI could not keep the InputDevice class".to_owned());
            }
            let get_static = functions
                .GetStaticMethodID
                .ok_or("JNI has no GetStaticMethodID")?;
            let static_method = |name: &CStr, signature: &CStr| {
                checked_id(
                    env,
                    get_static(env, class, name.as_ptr(), signature.as_ptr()),
                )
            };
            let get_method = functions.GetMethodID.ok_or("JNI has no GetMethodID")?;
            let method = |name: &CStr, signature: &CStr| {
                checked_id(
                    env,
                    get_method(env, class, name.as_ptr(), signature.as_ptr()),
                )
            };
            let vibrator_class = find_class(env, c"android/os/Vibrator".as_ptr());
            if vibrator_class.is_null() {
                clear_exception(env);
                return Err("class android.os.Vibrator not found".to_owned());
            }
            let has_vibrator = checked_id(
                env,
                get_method(
                    env,
                    vibrator_class,
                    c"hasVibrator".as_ptr(),
                    c"()Z".as_ptr(),
                ),
            );
            delete_local(env, vibrator_class);
            Ok(Self {
                vm,
                class,
                get_device_ids: static_method(c"getDeviceIds", c"()[I")?,
                get_device: static_method(c"getDevice", c"(I)Landroid/view/InputDevice;")?,
                get_name: method(c"getName", c"()Ljava/lang/String;")?,
                get_sources: method(c"getSources", c"()I")?,
                get_keyboard_type: method(c"getKeyboardType", c"()I")?,
                is_virtual: method(c"isVirtual", c"()Z")?,
                get_motion_range: method(
                    c"getMotionRange",
                    c"(I)Landroid/view/InputDevice$MotionRange;",
                )?,
                get_vendor_id: method(c"getVendorId", c"()I")?,
                get_product_id: method(c"getProductId", c"()I")?,
                get_vibrator: method(c"getVibrator", c"()Landroid/os/Vibrator;")?,
                has_vibrator: has_vibrator?,
            })
        }
    }

    /// Replace `out` with the ids of every device Android knows now.
    pub(super) fn ids(&self, out: &mut Vec<i32>) -> Result<(), String> {
        out.clear();
        // SAFETY: on the thread and with the ids established in `new`.
        unsafe {
            let env = env(self.vm)?;
            let functions = &**env;
            let call = functions
                .CallStaticObjectMethodA
                .ok_or("JNI has no CallStaticObjectMethodA")?;
            let length = functions
                .GetArrayLength
                .ok_or("JNI has no GetArrayLength")?;
            let region = functions
                .GetIntArrayRegion
                .ok_or("JNI has no GetIntArrayRegion")?;
            let delete_local = functions
                .DeleteLocalRef
                .ok_or("JNI has no DeleteLocalRef")?;
            let array = call(env, self.class, self.get_device_ids, [].as_ptr());
            if array.is_null() || take_exception(env) {
                return Err("InputDevice.getDeviceIds failed".to_owned());
            }
            let count = length(env, array);
            out.resize(count.max(0) as usize, 0);
            region(env, array, 0, count, out.as_mut_ptr());
            delete_local(env, array);
            if take_exception(env) {
                out.clear();
                return Err("reading the device ids failed".to_owned());
            }
        }
        Ok(())
    }

    /// What Android says about device `id`, or `None` if it doesn't know it.
    pub(super) fn info(&self, id: i32) -> Option<DeviceInfo> {
        // SAFETY: on the thread and with the ids established in `new`. The
        // local frame releases every reference created inside it.
        unsafe {
            let env = env(self.vm).ok()?;
            let functions = &**env;
            let push_frame = functions.PushLocalFrame?;
            let pop_frame = functions.PopLocalFrame?;
            if push_frame(env, 9 + axis::READ.len() as jint) != JNI_OK {
                clear_exception(env);
                return None;
            }
            let info = self.read_info(env, id);
            pop_frame(env, std::ptr::null_mut());
            clear_exception(env);
            info
        }
    }

    unsafe fn read_info(&self, env: *mut JNIEnv, id: i32) -> Option<DeviceInfo> {
        let functions = &**env;
        let call_static = functions.CallStaticObjectMethodA?;
        let call_object = functions.CallObjectMethodA?;
        let call_int = functions.CallIntMethodA?;
        let call_bool = functions.CallBooleanMethodA?;
        let device = call_static(
            env,
            self.class,
            self.get_device,
            [jvalue { i: id }].as_ptr(),
        );
        if device.is_null() || take_exception(env) {
            return None;
        }
        let name = call_object(env, device, self.get_name, [].as_ptr());
        let sources = call_int(env, device, self.get_sources, [].as_ptr());
        let keyboard_type = call_int(env, device, self.get_keyboard_type, [].as_ptr());
        let is_virtual = call_bool(env, device, self.is_virtual, [].as_ptr());
        let vendor_id = call_int(env, device, self.get_vendor_id, [].as_ptr());
        let product_id = call_int(env, device, self.get_product_id, [].as_ptr());
        if take_exception(env) {
            return None;
        }
        // Never null: a device without motors has a vibrator that says so.
        let vibrator = call_object(env, device, self.get_vibrator, [].as_ptr());
        let has_vibrator =
            !vibrator.is_null() && call_bool(env, vibrator, self.has_vibrator, [].as_ptr()) != 0;
        if take_exception(env) {
            return None;
        }
        let mut axes = AxisSet::default();
        for axis in axis::READ {
            let range = call_object(
                env,
                device,
                self.get_motion_range,
                [jvalue { i: axis }].as_ptr(),
            );
            if take_exception(env) {
                return None;
            }
            if !range.is_null() {
                axes = axes.with(axis);
            }
        }
        Some(DeviceInfo {
            name: java_string(env, name),
            sources: sources as u32,
            alphabetic: keyboard_type == KEYBOARD_TYPE_ALPHABETIC,
            is_virtual: is_virtual != 0,
            axes,
            vendor_id: vendor_id as u16,
            product_id: product_id as u16,
            has_vibrator,
        })
    }

    /// A global reference to device `id`'s vibrator, if it has motors. The
    /// caller deletes it.
    pub(super) fn vibrator(&self, id: i32) -> Option<jobject> {
        // SAFETY: on the thread and with the ids established in `new`. The
        // local frame releases every reference created inside it.
        unsafe {
            let env = env(self.vm).ok()?;
            let functions = &**env;
            let push_frame = functions.PushLocalFrame?;
            let pop_frame = functions.PopLocalFrame?;
            let call_static = functions.CallStaticObjectMethodA?;
            let call_object = functions.CallObjectMethodA?;
            let call_bool = functions.CallBooleanMethodA?;
            let new_global = functions.NewGlobalRef?;
            if push_frame(env, 2) != JNI_OK {
                clear_exception(env);
                return None;
            }
            let device = call_static(
                env,
                self.class,
                self.get_device,
                [jvalue { i: id }].as_ptr(),
            );
            let mut global = std::ptr::null_mut();
            if !device.is_null() && !take_exception(env) {
                let vibrator = call_object(env, device, self.get_vibrator, [].as_ptr());
                if !vibrator.is_null()
                    && call_bool(env, vibrator, self.has_vibrator, [].as_ptr()) != 0
                    && !take_exception(env)
                {
                    global = new_global(env, vibrator);
                }
            }
            pop_frame(env, std::ptr::null_mut());
            clear_exception(env);
            (!global.is_null()).then_some(global)
        }
    }
}

/// The JNI environment of this thread, attaching it if nothing has yet.
pub(super) unsafe fn env(vm: *mut JavaVM) -> Result<*mut JNIEnv, String> {
    let get_env = (**vm).GetEnv.ok_or("JavaVM has no GetEnv")?;
    let mut env: *mut c_void = std::ptr::null_mut();
    match get_env(vm, &mut env, JNI_VERSION_1_6) {
        JNI_OK => Ok(env.cast()),
        JNI_EDETACHED => {
            let attach = (**vm)
                .AttachCurrentThread
                .ok_or("JavaVM has no AttachCurrentThread")?;
            if attach(vm, &mut env, std::ptr::null_mut()) == JNI_OK {
                Ok(env.cast())
            } else {
                Err("could not attach to the Java VM".to_owned())
            }
        }
        code => Err(format!("JavaVM.GetEnv failed with {code}")),
    }
}

unsafe fn checked_id(env: *mut JNIEnv, id: jmethodID) -> Result<jmethodID, String> {
    if id.is_null() || take_exception(env) {
        clear_exception(env);
        return Err("an InputDevice method is missing".to_owned());
    }
    Ok(id)
}

unsafe fn java_string(env: *mut JNIEnv, string: jobject) -> String {
    let functions = &**env;
    let (Some(get_chars), Some(release_chars)) =
        (functions.GetStringUTFChars, functions.ReleaseStringUTFChars)
    else {
        return String::new();
    };
    if string.is_null() {
        return String::new();
    }
    let chars = get_chars(env, string, std::ptr::null_mut());
    if chars.is_null() {
        clear_exception(env);
        return String::new();
    }
    let text = CStr::from_ptr(chars).to_string_lossy().into_owned();
    release_chars(env, string, chars);
    text
}

/// Clear any pending Java exception, and say whether there was one.
pub(super) unsafe fn take_exception(env: *mut JNIEnv) -> bool {
    let functions = &**env;
    let (Some(check), Some(clear)) = (functions.ExceptionCheck, functions.ExceptionClear) else {
        return false;
    };
    let pending = check(env) != 0;
    if pending {
        clear(env);
    }
    pending
}

unsafe fn clear_exception(env: *mut JNIEnv) {
    take_exception(env);
}
