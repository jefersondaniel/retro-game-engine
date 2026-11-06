//! Android: rumbling a pad through its own `InputDevice.getVibrator()`.
//!
//! Every Android version from API 16 gives an input device a `Vibrator`;
//! `hasVibrator` says whether the pad has motors, and `DeviceInfo` carries
//! that answer to `ControllerSnapshot::has_rumble`. The vibrator takes one
//! strength, so a request plays at the stronger of its two motors. Before
//! Android 12 the input service ignores the strength and runs the pad's
//! motors at a level of its own (in AOSP 8.1, `InputManager.InputDeviceVibrator`
//! turns a one-shot effect into an on/off pattern); from Android 12 it uses
//! the strength, for all of the pad's motors together. Calling it needs no
//! permission: the input service checks none (AOSP 5.1, 8.1, 12, 13 and 14).
//!
//! `VibrationEffect.createOneShot(ms, amplitude)` exists from API 26; below it
//! the host calls `vibrate(ms)`. The class is looked up once, and its absence
//! picks the older call, so no version number is read. Both calls replace
//! whatever the vibrator plays, and `cancel` stops it.
//!
//! A pad without motors gets nothing. The phone's own vibrator is not a pad's
//! and is never used here.
//!
//! Each request is a few JNI calls and one call into the system's input
//! service, so the host makes at most one per slot per frame. Called only on
//! the `android_main` thread.

use engine_core::{
    host::rumble::{amplitude_255, take_requests, whole_millis, RumbleRequest},
    log, ControllerSlot, Rumble, RumbleEffect, MAX_CONTROLLERS,
};
use jni_sys::{jclass, jlong, jmethodID, jobject, jvalue, JNIEnv, JavaVM};

use super::android_devices::{env, take_exception, InputDevices};
use super::android_pads::PadTable;
use crate::app::android::android_app;

/// `VibrationEffect.createOneShot` and the `vibrate` that takes its result,
/// from API 26.
struct OneShot {
    /// A global reference, kept for the life of the process.
    class: jclass,
    create: jmethodID,
    vibrate: jmethodID,
}

/// The vibrator of the device in one slot.
struct SlotVibrator {
    device: i32,
    /// A global reference, or null when the device has no motors.
    vibrator: jobject,
}

pub(super) struct PadRumble {
    vm: *mut JavaVM,
    vibrate_millis: jmethodID,
    cancel: jmethodID,
    one_shot: Option<OneShot>,
    slots: [Option<SlotVibrator>; MAX_CONTROLLERS],
    failure_logged: bool,
}

impl PadRumble {
    pub(super) fn new() -> Result<Self, String> {
        let vm: *mut JavaVM = android_app().vm_as_ptr().cast();
        // SAFETY: the pointer comes from the live `AndroidApp`, this runs on the
        // `android_main` thread, and every id is checked before it is stored.
        unsafe {
            let env = env(vm)?;
            let functions = &**env;
            let find_class = functions.FindClass.ok_or("JNI has no FindClass")?;
            let get_method = functions.GetMethodID.ok_or("JNI has no GetMethodID")?;
            let get_static = functions
                .GetStaticMethodID
                .ok_or("JNI has no GetStaticMethodID")?;
            let new_global = functions.NewGlobalRef.ok_or("JNI has no NewGlobalRef")?;
            let delete_local = functions
                .DeleteLocalRef
                .ok_or("JNI has no DeleteLocalRef")?;

            let vibrator = find_class(env, c"android/os/Vibrator".as_ptr());
            if vibrator.is_null() {
                take_exception(env);
                return Err("class android.os.Vibrator not found".to_owned());
            }
            // A lookup that fails leaves an exception, which has to be cleared before the next
            // JNI call: Android before 8.0 has no VibrationEffect.
            let vibrate_millis = get_method(env, vibrator, c"vibrate".as_ptr(), c"(J)V".as_ptr());
            let cancel = if lookup_failed(env, vibrate_millis) {
                std::ptr::null_mut()
            } else {
                get_method(env, vibrator, c"cancel".as_ptr(), c"()V".as_ptr())
            };
            if lookup_failed(env, cancel) {
                delete_local(env, vibrator);
                return Err("android.os.Vibrator has no vibrate(long) or cancel()".to_owned());
            }

            let one_shot = 'one_shot: {
                let effect = find_class(env, c"android/os/VibrationEffect".as_ptr());
                if lookup_failed(env, effect) {
                    break 'one_shot None;
                }
                let create = get_static(
                    env,
                    effect,
                    c"createOneShot".as_ptr(),
                    c"(JI)Landroid/os/VibrationEffect;".as_ptr(),
                );
                let vibrate = if lookup_failed(env, create) {
                    std::ptr::null_mut()
                } else {
                    get_method(
                        env,
                        vibrator,
                        c"vibrate".as_ptr(),
                        c"(Landroid/os/VibrationEffect;)V".as_ptr(),
                    )
                };
                if lookup_failed(env, vibrate) {
                    delete_local(env, effect);
                    break 'one_shot None;
                }
                let class = new_global(env, effect);
                delete_local(env, effect);
                if lookup_failed(env, class) {
                    break 'one_shot None;
                }
                Some(OneShot {
                    class,
                    create,
                    vibrate,
                })
            };
            delete_local(env, vibrator);
            Ok(Self {
                vm,
                vibrate_millis,
                cancel,
                one_shot,
                slots: std::array::from_fn(|_| None),
                failure_logged: false,
            })
        }
    }

    /// Apply this frame's requests to the pads in their slots.
    pub(super) fn apply(&mut self, rumble: &mut Rumble, pads: &PadTable, devices: &InputDevices) {
        for (slot, request) in take_requests(rumble) {
            let Some(device) = pads.device_in_slot(slot) else {
                continue;
            };
            let vibrator = self.vibrator(slot, device, devices);
            if vibrator.is_null() {
                continue;
            }
            // SAFETY: on the thread and with the ids established in `new`, on
            // a live global reference.
            let result = unsafe { self.send(vibrator, request) };
            if let Err(error) = result {
                if !self.failure_logged {
                    self.failure_logged = true;
                    log::warn!("android rumble: {error}");
                }
            }
        }
    }

    /// The vibrator of `device`, looked up again when another device took
    /// the slot.
    fn vibrator(&mut self, slot: ControllerSlot, device: i32, devices: &InputDevices) -> jobject {
        let entry = &mut self.slots[slot.index()];
        if entry.as_ref().is_some_and(|known| known.device == device) {
            return entry
                .as_ref()
                .map_or(std::ptr::null_mut(), |known| known.vibrator);
        }
        if let Some(old) = entry.take() {
            // SAFETY: a global reference this table created.
            unsafe { delete_global(self.vm, old.vibrator) };
        }
        let vibrator = devices.vibrator(device).unwrap_or(std::ptr::null_mut());
        *entry = Some(SlotVibrator { device, vibrator });
        vibrator
    }

    unsafe fn send(&self, vibrator: jobject, request: RumbleRequest) -> Result<(), String> {
        let env = env(self.vm)?;
        let functions = &**env;
        let call_void = functions
            .CallVoidMethodA
            .ok_or("JNI has no CallVoidMethodA")?;
        match request {
            RumbleRequest::Stop => call_void(env, vibrator, self.cancel, [].as_ptr()),
            RumbleRequest::Play(effect) => self.play(env, vibrator, effect)?,
        }
        if take_exception(env) {
            return Err("the vibrator refused the request".to_owned());
        }
        Ok(())
    }

    unsafe fn play(
        &self,
        env: *mut JNIEnv,
        vibrator: jobject,
        effect: RumbleEffect,
    ) -> Result<(), String> {
        let functions = &**env;
        let call_void = functions
            .CallVoidMethodA
            .ok_or("JNI has no CallVoidMethodA")?;
        let millis = jlong::from(whole_millis(effect.duration()));
        let Some(one_shot) = &self.one_shot else {
            call_void(
                env,
                vibrator,
                self.vibrate_millis,
                [jvalue { j: millis }].as_ptr(),
            );
            return Ok(());
        };
        let call_static = functions
            .CallStaticObjectMethodA
            .ok_or("JNI has no CallStaticObjectMethodA")?;
        let delete_local = functions
            .DeleteLocalRef
            .ok_or("JNI has no DeleteLocalRef")?;
        let amplitude = amplitude_255(effect.strong().max(effect.weak()));
        let shot = call_static(
            env,
            one_shot.class,
            one_shot.create,
            [jvalue { j: millis }, jvalue { i: amplitude }].as_ptr(),
        );
        if lookup_failed(env, shot) {
            return Err("VibrationEffect.createOneShot failed".to_owned());
        }
        call_void(
            env,
            vibrator,
            one_shot.vibrate,
            [jvalue { l: shot }].as_ptr(),
        );
        delete_local(env, shot);
        Ok(())
    }
}

impl Drop for PadRumble {
    /// Stop every pad this host rumbled and release the references.
    fn drop(&mut self) {
        let slots = std::mem::replace(&mut self.slots, std::array::from_fn(|_| None));
        for entry in slots.into_iter().flatten() {
            if entry.vibrator.is_null() {
                continue;
            }
            // SAFETY: on the `android_main` thread, with global references
            // this table created.
            unsafe {
                let _ = self.send(entry.vibrator, RumbleRequest::Stop);
                delete_global(self.vm, entry.vibrator);
            }
        }
    }
}

/// Whether a JNI lookup gave nothing or threw; a pending exception is cleared either way.
unsafe fn lookup_failed<T>(env: *mut JNIEnv, found: *mut T) -> bool {
    let threw = take_exception(env);
    threw || found.is_null()
}

unsafe fn delete_global(vm: *mut JavaVM, reference: jobject) {
    if reference.is_null() {
        return;
    }
    let Ok(env) = env(vm) else {
        return;
    };
    if let Some(delete) = (**env).DeleteGlobalRef {
        delete(env, reference);
    }
}
