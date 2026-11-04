# 0054. The Android host reads its own input queue

- Status: Accepted
- Date: 2026-11-04

## Context

Android controllers were one combined pad in slot 0, with no sticks, hats, analog
triggers, names or disconnects, and a keyboard's arrows pressed its D-pad. The cause
is winit 0.30's Android backend: it drains the activity's input queue itself, hands
over keys and touches only, makes the device id opaque, and turns joystick motion
into touches. An unhandled event also has effects of its own: Android turns joystick
motion into D-pad keys (`ViewRootImpl.SyntheticJoystickHandler`) and game buttons
into fallback keys (`Generic.kcm`: `BUTTON_B` to `BACK`, which closes the app).

Other engines get this from Java. Godot (b251066) and SDL (d6fbbbe), which LÖVE uses,
take events and hot-plug from an `Activity` with an `InputDeviceListener`. RetroArch
(3662cb4) reads the queue from C, but its `NativeActivity` subclass still adds a
listener. Google's Game Controller Library loads its own Java classes. Bevy (ae61521,
through gilrs-core 0.6.8) and miniquad (39c928f) have no Android pads. No engine we
read polls for devices, and none reads the queue next to winit.

## Decision

- **The host reads the queue for keys, touches and pads, and winit reads none of
  it.** `new_events` takes the queue's single receiver and drains it. The receiver is
  held until `about_to_wait`, so winit's drain in that iteration fails and skips. It
  is also drained right before each sample. It must be released before the loop polls,
  because Android may replace the queue then. winit still supplies the window,
  lifecycle and focus.
- **Pads are classified per device.** `JOYSTICK`, or `GAMEPAD` without letter keys, is
  a pad, except Godot's list of fingerprint readers. The source of a key event isn't
  used for this: Android gives a device one key source, and a stick whose buttons are
  all `BUTTON_1..16` sends plain `KEYBOARD`. Only when no real device can answer (not
  in Android's list yet, or the virtual device) does the event's own source decide.
- **A key device with only a D-pad and center stands in for a pad.** It has no game
  source and no letter keys, and it may be a device's only control. It takes a slot on
  its first press and gives it up when a real pad connects, so the first pad is always
  slot 0. Godot treats such a device as a keyboard, which would leave a game with no
  arrows bound unusable; RetroArch holds it at port 0 until a pad displaces it, as here.
  Its arrows also reach the keyboard. Real keyboards never press a pad.
- **Slots are the existing native rule:** first free, kept while connected, refilled.
- **Devices are found by scanning** `InputDevice.getDeviceIds` through JNI once a
  second, on focus gain, and at once for an unknown id or a joystick cancel. A listener
  would need a class in the APK, which ADR 0024 rules out and JNI can't define. The
  scan cost 34 to 190 µs on a Cortex-A7. Device ids are never reused, so an unknown id
  below the newest listed is a late event from a removed device and is dropped.
- **Axes:** left stick `X`/`Y`, right stick `Z`/`RZ`, or `RX`/`RY` on a device with no
  `Z`/`RZ`. D-pad is `HAT_X`/`HAT_Y` or-ed with the D-pad keys, so either source can
  hold it. Triggers are the larger of `LTRIGGER`/`BRAKE` and `RTRIGGER`/`GAS`, or-ed
  with `BUTTON_L2`/`R2`, and stay digital (past 0.5, released below 0.4). Historical
  samples are read, with their times, so a hat tap inside one batch survives.
- **A pad with all of `Z`, `RZ`, `RX`, `RY` and no trigger axes** has no layout file, and
  has the stick on one pair and triggers, resting at -1, on the other. Nothing Android
  reports says which. We take SDL's design: `RX`/`RY` is the stick, and a short list by
  vendor and product id names the exceptions. SDL's list also fixes key codes on such
  pads: raw Sony pads send their HID buttons in order, so Cross arrives as `BUTTON_B`.
  We read vendor and product through JNI, from API 19. We convert SDL's entries into
  our own table rather than parse its mapping strings.
- **Beyond SDL, an unlisted pad is corrected at run time,** by where its axes settle after
  moving, because a stick returns to 0 and a trigger to -1. Returning to center for 0.5 s
  decides the layout for good. Resting at -1 for 1 s only changes the guess, because a
  stick can be held hard over, and that stick proves itself when it next centers. Godot
  (b251066) has no such step: its fallback assigns axes by position, which on these pads
  is wrong for both layouts, and its database matches the first 16 characters of the name.
- **Pads that name their faces by label** (mostly 8BitDo, also from SDL's list) have
  `BUTTON_B` at the south, so their face buttons are swapped back into place. The Switch
  Pro's entries in SDL's list disagree with each other and aren't taken.
- **Keys on a pad:** the named buttons, plus `BACK` to `Select` and `MENU` to `Start`
  as in SDL and Godot, `BUTTON_C`/`Z` to the shoulders where the default mapping puts
  the fighter buttons C and Z, and `BUTTON_1..16` in `ControllerButton::ALL` order.
- **Handled:** joystick motion and every game button are always handled, used or not,
  so Android's fallbacks never fire. Android's guide says to leave unused events
  unhandled; these two are the exception because of the effects above. Any other key
  the engine has no use for stays unhandled, so volume and media keys keep working.

Rejected: Godot's name-keyed database (unknown pads stay wrong, and only 73 of its 296
Android entries can match on Android); forking winit (upstream closed #4616 and #4618 unmerged and considers pads
out of scope, so the fork would stay ours); winit 0.31 (exposes the raw id but has the
same drain and no axes); Java (ADR 0024); the Game Controller Library (Java classes
plus `c++_shared`); reading the queue only in `new_events` and leaving the rest to
winit (an event arriving in between would lose its device, and a lost release would
leave a button stuck).

## Consequences

- Android no longer needs winit for input, at the cost of a key table copied from
  winit's private one, and a touch path of our own.
- The hold relies on winit logging and carrying on when the receiver is taken
  (`tracing::warn!` once per iteration, invisible unless a game installs a `tracing`
  subscriber). Recheck this on any winit update.
- A pad takes up to a second to appear, and to leave if no cancel hints at it.
- An unlisted pad with its stick on `Z`/`RZ` reads wrong until corrected: its first
  trigger press looks like stick movement, and a held stick can flip the guess for as
  long as it is held. A trigger half pressed near its center for 0.5 s could settle the
  wrong layout until the pad reconnects. The thresholds come from reading the axes'
  ranges and from virtual pads, and no physical pad has tried them.
- The exception list covers what SDL lists. A pad missing from it can still have swapped
  faces, and we can't detect that.
- If a pad's first event beats Android's list, its slot stays unnamed until it reconnects.
- **Evidence:** real virtual pads through `/dev/uhid` (`scripts/android/virtual_pad.py`)
  on API 27, on an Adreno 308 and a Mali-T720 phone: two pads, names, sticks, hat, the
  L2 key, unplugging. On the Adreno also triggers on `BRAKE`/`GAS`, both four-axis
  layouts with correction, a listed PS4 id for its axes, unplugging with a button held,
  reconnecting, focus loss, sub-frame taps, touch, Back and Menu, volume and keyboard
  arrows. API 22 can't create devices, so events were injected on a Mali-450
  device: this covers the queue and mapping but not Android's classification, and Fire
  OS drops injected keys from a device id it doesn't know, so they went through the
  virtual id. **No physical pad has been tried**; see `spec/backlog.md`.
