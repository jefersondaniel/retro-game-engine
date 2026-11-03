//! Linux and the BSDs: `org.freedesktop.ScreenSaver.Inhibit` on the session bus.
//!
//! Desktop environments such as GNOME and KDE answer this name, on X11 and on
//! Wayland alike, while winit has no such call and Wayland's idle-inhibit
//! protocol would miss every X11 session. Godot and SDL use this same interface
//! through the same library. Sessions without the service (a bare window manager
//! or compositor) get a logged warning; see `spec/backlog.md`.
//!
//! libdbus is opened at run time, as Godot and SDL do: it is on nearly every
//! desktop, but a game must still start without it, and building the engine
//! must not need its development package.
//!
//! All D-Bus work runs on one thread, started the first time a game asks. The
//! calls wait for a reply from another process, which `Game::frame` must never
//! do. The thread owns the connection and ends when `ScreenIdle` drops. The
//! service also forgets the inhibit when the connection closes, which is what
//! ends it if the process dies first.

use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::sync::mpsc::{channel, Receiver, Sender};

use libloading::Library;

const LIBRARY: &str = "libdbus-1.so.3";
const SCREEN_SAVER: &CStr = c"org.freedesktop.ScreenSaver";
const SCREEN_SAVER_PATH: &CStr = c"/org/freedesktop/ScreenSaver";
const REASON: &CStr = c"The game asked to keep the screen on";
/// Long enough for the bus to start an activatable service.
const REPLY_TIMEOUT_MS: c_int = 5_000;

pub(super) struct ScreenIdle {
    game_title: String,
    requests: Option<Sender<bool>>,
}

impl ScreenIdle {
    pub(super) fn new(game_title: &str) -> Self {
        Self {
            game_title: game_title.to_owned(),
            requests: None,
        }
    }

    pub(super) fn set(&mut self, on: bool) {
        let game_title = &self.game_title;
        let requests = self.requests.get_or_insert_with(|| {
            let (sender, receiver) = channel();
            let name = sanitized_app_name(game_title);
            let spawned = std::thread::Builder::new()
                .name("engine-screen-idle".to_owned())
                .spawn(move || serve_requests(&name, receiver));
            if let Err(error) = spawned {
                engine_core::log::warn!("could not keep the screen on: {error}");
            }
            sender
        });
        // Only fails if the thread could not start, which was just reported.
        let _ = requests.send(on);
    }
}

/// D-Bus strings hold no NUL, and a game title may.
fn sanitized_app_name(title: &str) -> CString {
    CString::new(title.replace('\0', "")).unwrap_or_default()
}

fn serve_requests(app_name: &CStr, requests: Receiver<bool>) {
    let mut bus = None;
    let mut cookie = None;
    let mut warned = false;
    for on in requests {
        let result = apply(on, app_name, &mut bus, &mut cookie);
        if let Err(error) = result {
            // A game may toggle this for every scene; one warning says it all.
            if !warned {
                warned = true;
                engine_core::log::warn!(
                    "could not keep the screen on: {error}; it will follow the idle timeout"
                );
            }
        }
    }
    if let (Some(bus), Some(cookie)) = (&bus, cookie) {
        let _ = bus.uninhibit(cookie);
    }
}

fn apply(
    on: bool,
    app_name: &CStr,
    bus: &mut Option<SessionBus>,
    cookie: &mut Option<c_uint>,
) -> Result<(), String> {
    if on {
        if bus.is_none() {
            *bus = Some(SessionBus::connect()?);
        }
        if let Some(bus) = bus {
            *cookie = Some(bus.inhibit(SCREEN_SAVER, app_name)?);
        }
    } else if let (Some(bus), Some(held)) = (bus.as_ref(), cookie.take()) {
        bus.uninhibit(held)?;
    }
    Ok(())
}

// From dbus-protocol.h and dbus-shared.h. Stable: part of the D-Bus ABI.
const DBUS_BUS_SESSION: c_int = 0;
const DBUS_TYPE_INVALID: c_int = 0;
const DBUS_TYPE_STRING: c_int = b's' as c_int;
const DBUS_TYPE_UINT32: c_int = b'u' as c_int;

/// Matches libdbus's public `DBusError`, including its reserved fields.
#[repr(C)]
struct DBusError {
    name: *const c_char,
    message: *const c_char,
    flags: c_uint,
    padding: *mut c_void,
}

/// The few libdbus functions this needs, resolved from the loaded library.
struct LibDbus {
    error_init: unsafe extern "C" fn(*mut DBusError),
    error_free: unsafe extern "C" fn(*mut DBusError),
    bus_get_private: unsafe extern "C" fn(c_int, *mut DBusError) -> *mut c_void,
    set_exit_on_disconnect: unsafe extern "C" fn(*mut c_void, c_uint),
    connection_close: unsafe extern "C" fn(*mut c_void),
    connection_unref: unsafe extern "C" fn(*mut c_void),
    new_method_call: unsafe extern "C" fn(
        *const c_char,
        *const c_char,
        *const c_char,
        *const c_char,
    ) -> *mut c_void,
    append_args: unsafe extern "C" fn(*mut c_void, c_int, ...) -> c_uint,
    get_args: unsafe extern "C" fn(*mut c_void, *mut DBusError, c_int, ...) -> c_uint,
    send_and_block:
        unsafe extern "C" fn(*mut c_void, *mut c_void, c_int, *mut DBusError) -> *mut c_void,
    message_unref: unsafe extern "C" fn(*mut c_void),
    /// Keeps the functions above loaded; declared last so it drops last.
    _library: Library,
}

impl LibDbus {
    fn load() -> Result<Self, String> {
        // SAFETY: libdbus has no load-time side effects, and each type below
        // matches the function's signature in the libdbus headers.
        unsafe {
            let library =
                Library::new(LIBRARY).map_err(|error| format!("{LIBRARY} not found: {error}"))?;
            Ok(Self {
                error_init: symbol(&library, b"dbus_error_init\0")?,
                error_free: symbol(&library, b"dbus_error_free\0")?,
                bus_get_private: symbol(&library, b"dbus_bus_get_private\0")?,
                set_exit_on_disconnect: symbol(
                    &library,
                    b"dbus_connection_set_exit_on_disconnect\0",
                )?,
                connection_close: symbol(&library, b"dbus_connection_close\0")?,
                connection_unref: symbol(&library, b"dbus_connection_unref\0")?,
                new_method_call: symbol(&library, b"dbus_message_new_method_call\0")?,
                append_args: symbol(&library, b"dbus_message_append_args\0")?,
                get_args: symbol(&library, b"dbus_message_get_args\0")?,
                send_and_block: symbol(&library, b"dbus_connection_send_with_reply_and_block\0")?,
                message_unref: symbol(&library, b"dbus_message_unref\0")?,
                _library: library,
            })
        }
    }
}

/// # Safety
/// `T` must be the function pointer type of the symbol called `name`.
unsafe fn symbol<T: Copy>(library: &Library, name: &[u8]) -> Result<T, String> {
    library
        .get::<T>(name)
        .map(|symbol| *symbol)
        .map_err(|error| format!("{LIBRARY} is missing a function: {error}"))
}

/// A private session-bus connection. Private so closing it cannot touch a
/// shared one another library in the process may be using. Used only from the
/// worker thread.
struct SessionBus {
    lib: LibDbus,
    connection: *mut c_void,
}

impl SessionBus {
    fn connect() -> Result<Self, String> {
        let lib = LibDbus::load()?;
        let mut error = new_error(&lib);
        // SAFETY: `error` was initialized above and the bus type is valid.
        let connection = unsafe { (lib.bus_get_private)(DBUS_BUS_SESSION, &mut error) };
        if connection.is_null() {
            return Err(take_error(&lib, &mut error, "no D-Bus session bus"));
        }
        // SAFETY: `connection` was just returned and is live. Without this,
        // libdbus calls `exit()` on the whole process if the bus goes away.
        unsafe { (lib.set_exit_on_disconnect)(connection, 0) };
        Ok(Self { lib, connection })
    }

    /// `destination` is a parameter so tests can name a service that does not
    /// exist instead of inhibiting the real session.
    fn inhibit(&self, destination: &CStr, app_name: &CStr) -> Result<c_uint, String> {
        let message = self.new_call(destination, c"Inhibit")?;
        let (app, reason) = (app_name.as_ptr(), REASON.as_ptr());
        // SAFETY: `message` is live; the variadic list is (type, pointer to
        // value) pairs ending in INVALID, and `app` and `reason` outlive the
        // call, which copies the strings.
        let appended = unsafe {
            (self.lib.append_args)(
                message,
                DBUS_TYPE_STRING,
                &app as *const *const c_char,
                DBUS_TYPE_STRING,
                &reason as *const *const c_char,
                DBUS_TYPE_INVALID,
            )
        };
        let reply = self.send(message, appended)?;
        let mut error = new_error(&self.lib);
        let mut cookie: c_uint = 0;
        // SAFETY: `reply` is live, `error` is initialized, and `cookie`
        // matches the UINT32 the list asks for.
        let parsed = unsafe {
            let parsed = (self.lib.get_args)(
                reply,
                &mut error,
                DBUS_TYPE_UINT32,
                &mut cookie as *mut c_uint,
                DBUS_TYPE_INVALID,
            );
            (self.lib.message_unref)(reply);
            parsed
        };
        if parsed == 0 {
            return Err(take_error(&self.lib, &mut error, "unexpected reply"));
        }
        Ok(cookie)
    }

    fn uninhibit(&self, cookie: c_uint) -> Result<(), String> {
        let message = self.new_call(SCREEN_SAVER, c"UnInhibit")?;
        // SAFETY: as in `inhibit`, with one UINT32.
        let appended = unsafe {
            (self.lib.append_args)(
                message,
                DBUS_TYPE_UINT32,
                &cookie as *const c_uint,
                DBUS_TYPE_INVALID,
            )
        };
        let reply = self.send(message, appended)?;
        // SAFETY: `reply` is live and owned here.
        unsafe { (self.lib.message_unref)(reply) };
        Ok(())
    }

    fn new_call(&self, destination: &CStr, method: &CStr) -> Result<*mut c_void, String> {
        // SAFETY: all four strings are valid, NUL-terminated D-Bus names, and
        // libdbus copies them.
        let message = unsafe {
            (self.lib.new_method_call)(
                destination.as_ptr(),
                SCREEN_SAVER_PATH.as_ptr(),
                SCREEN_SAVER.as_ptr(),
                method.as_ptr(),
            )
        };
        if message.is_null() {
            return Err("could not build a D-Bus message".to_owned());
        }
        Ok(message)
    }

    /// Sends `message`, consuming it, and returns the reply the caller owns.
    fn send(&self, message: *mut c_void, appended: c_uint) -> Result<*mut c_void, String> {
        let mut error = new_error(&self.lib);
        // SAFETY: `message` is live and released on every path, the connection
        // is live for `self`, and `error` is initialized.
        let reply = unsafe {
            let reply = if appended == 0 {
                std::ptr::null_mut()
            } else {
                (self.lib.send_and_block)(self.connection, message, REPLY_TIMEOUT_MS, &mut error)
            };
            (self.lib.message_unref)(message);
            reply
        };
        if reply.is_null() {
            return Err(take_error(&self.lib, &mut error, "D-Bus call failed"));
        }
        Ok(reply)
    }
}

impl Drop for SessionBus {
    fn drop(&mut self) {
        // SAFETY: a private connection must be closed before its last unref,
        // and `self` holds that last reference.
        unsafe {
            (self.lib.connection_close)(self.connection);
            (self.lib.connection_unref)(self.connection);
        }
    }
}

fn new_error(lib: &LibDbus) -> DBusError {
    let mut error = DBusError {
        name: std::ptr::null(),
        message: std::ptr::null(),
        flags: 0,
        padding: std::ptr::null_mut(),
    };
    // SAFETY: `error` is a live struct with libdbus's layout.
    unsafe { (lib.error_init)(&mut error) };
    error
}

/// Describe `error` if libdbus set it, and free it.
fn take_error(lib: &LibDbus, error: &mut DBusError, fallback: &str) -> String {
    let text = if error.message.is_null() {
        fallback.to_owned()
    } else {
        // SAFETY: a set error's message is a valid C string until it is freed.
        let message = unsafe { CStr::from_ptr(error.message) };
        format!("{fallback}: {}", message.to_string_lossy())
    };
    // SAFETY: `error` was initialized by `new_error`.
    unsafe { (lib.error_free)(error) };
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the whole marshalling path without inhibiting the real session.
    /// A machine with no libdbus or bus fails earlier, which is also an error
    /// and not a crash: that is the behavior under test.
    #[test]
    fn a_missing_service_is_an_error_not_a_crash() {
        let result = SessionBus::connect()
            .and_then(|bus| bus.inhibit(c"org.retro_game_engine.NoSuchService", c"test"));
        assert!(result.is_err(), "got {result:?}");
    }

    #[test]
    fn a_title_with_a_nul_still_names_the_app() {
        assert_eq!(sanitized_app_name("a\0b").as_c_str(), c"ab");
    }
}
