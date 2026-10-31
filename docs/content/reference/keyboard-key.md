+++
title = "KeyboardKey"
[extra]
generated_by = "docs-generator"
+++

Name physical keyboard positions when defining the game’s default controls. `KeyA` denotes the A-position key in the portable mapping, not the character produced by the current keyboard layout. This is suitable for controls that should stay under the same fingers.

The vocabulary is the W3C `KeyboardEvent.code` physical set: letters, digits, punctuation, Tab, Caps Lock, Backspace, left and right Shift, Control, Alt, and Meta, the editing and navigation keys, arrows, the numpad, F1 to F12, Print Screen, Scroll Lock, and Pause. `code()` returns that name and `from_code` reads it back, which suits saved bindings. It is not text input: use a key's position, not the character it types.

In a browser, while the canvas has focus, the engine keeps bound keys from the page (`preventDefault`). It keeps other keys too, so arrows and Space do not scroll the page, except while Ctrl, Alt, or Meta is held, and except Tab and F1 to F12, which keep their browser behavior. Browsers keep some shortcuts for themselves, such as Ctrl+T, Ctrl+W, and Ctrl+1 to 8, and a game cannot receive them; operating systems may keep others, such as the Meta key. Prefer letters, digits, arrows, and Space for default controls.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: keyboard_key -->

```rust
pub fn keyboard_key() -> KeyboardBinding {
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right)
}
```
<!-- END COMPILED: keyboard_key -->

Pass the binding to `InputConfig::with_keyboard`. `ALL` and `COUNT` are useful for inspecting the supported set; `index` is its dense internal ordering, not an operating-system key code.

<a id="api-engine-3a-3aKeyboardKey"></a>

## API: `engine::KeyboardKey`

```rust
enum KeyboardKey
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

Available in the checked configurations: libretro, native, wasm.

A physical keyboard key, named by its W3C `KeyboardEvent.code`.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::KeyboardKey::ALL](#api-engine-3a-3aKeyboardKey-3a-3aALL) | <code>const ALL: &amp;'static [Self]</code> | Every supported physical key position in dense index order, useful for inspecting declarations or building control help. |
| [engine::KeyboardKey::AltLeft](#api-engine-3a-3aKeyboardKey-3a-3aAltLeft) | <code>AltLeft</code> | The left Alt (Option) key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::AltRight](#api-engine-3a-3aKeyboardKey-3a-3aAltRight) | <code>AltRight</code> | The right Alt (AltGr, Option) key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::ArrowDown](#api-engine-3a-3aKeyboardKey-3a-3aArrowDown) | <code>ArrowDown</code> | The down arrow key position. Map it to a portable player direction or another declared control. |
| [engine::KeyboardKey::ArrowLeft](#api-engine-3a-3aKeyboardKey-3a-3aArrowLeft) | <code>ArrowLeft</code> | The left arrow key position. Map it to a portable player direction or another declared control. |
| [engine::KeyboardKey::ArrowRight](#api-engine-3a-3aKeyboardKey-3a-3aArrowRight) | <code>ArrowRight</code> | The right arrow key position. Map it to a portable player direction or another declared control. |
| [engine::KeyboardKey::ArrowUp](#api-engine-3a-3aKeyboardKey-3a-3aArrowUp) | <code>ArrowUp</code> | The up arrow key position. Map it to a portable player direction or another declared control. |
| [engine::KeyboardKey::Backquote](#api-engine-3a-3aKeyboardKey-3a-3aBackquote) | <code>Backquote</code> | The backquote (`~`) key, left of 1 on US layouts position. |
| [engine::KeyboardKey::Backslash](#api-engine-3a-3aKeyboardKey-3a-3aBackslash) | <code>Backslash</code> | The backslash key position. |
| [engine::KeyboardKey::Backspace](#api-engine-3a-3aKeyboardKey-3a-3aBackspace) | <code>Backspace</code> | The Backspace key position. |
| [engine::KeyboardKey::BracketLeft](#api-engine-3a-3aKeyboardKey-3a-3aBracketLeft) | <code>BracketLeft</code> | The left bracket key position. |
| [engine::KeyboardKey::BracketRight](#api-engine-3a-3aKeyboardKey-3a-3aBracketRight) | <code>BracketRight</code> | The right bracket key position. |
| [engine::KeyboardKey::COUNT](#api-engine-3a-3aKeyboardKey-3a-3aCOUNT) | <code>const COUNT: usize</code> | Number of physical key positions supported by this vocabulary. It is not a platform scan-code range. |
| [engine::KeyboardKey::CapsLock](#api-engine-3a-3aKeyboardKey-3a-3aCapsLock) | <code>CapsLock</code> | The Caps Lock key position. |
| [engine::KeyboardKey::Comma](#api-engine-3a-3aKeyboardKey-3a-3aComma) | <code>Comma</code> | The comma key position. |
| [engine::KeyboardKey::ContextMenu](#api-engine-3a-3aKeyboardKey-3a-3aContextMenu) | <code>ContextMenu</code> | The context menu key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::ControlLeft](#api-engine-3a-3aKeyboardKey-3a-3aControlLeft) | <code>ControlLeft</code> | The left Control key position. |
| [engine::KeyboardKey::ControlRight](#api-engine-3a-3aKeyboardKey-3a-3aControlRight) | <code>ControlRight</code> | The right Control key position. |
| [engine::KeyboardKey::Delete](#api-engine-3a-3aKeyboardKey-3a-3aDelete) | <code>Delete</code> | The Delete (forward delete) key position. |
| [engine::KeyboardKey::Digit0](#api-engine-3a-3aKeyboardKey-3a-3aDigit0) | <code>Digit0</code> | Physical position of the top-row 0 digit key, not a numeric keypad key. |
| [engine::KeyboardKey::Digit1](#api-engine-3a-3aKeyboardKey-3a-3aDigit1) | <code>Digit1</code> | Physical position of the top-row 1 digit key, not a numeric keypad key. |
| [engine::KeyboardKey::Digit2](#api-engine-3a-3aKeyboardKey-3a-3aDigit2) | <code>Digit2</code> | Physical position of the top-row 2 digit key, not a numeric keypad key. |
| [engine::KeyboardKey::Digit3](#api-engine-3a-3aKeyboardKey-3a-3aDigit3) | <code>Digit3</code> | Physical position of the top-row 3 digit key, not a numeric keypad key. |
| [engine::KeyboardKey::Digit4](#api-engine-3a-3aKeyboardKey-3a-3aDigit4) | <code>Digit4</code> | Physical position of the top-row 4 digit key, not a numeric keypad key. |
| [engine::KeyboardKey::Digit5](#api-engine-3a-3aKeyboardKey-3a-3aDigit5) | <code>Digit5</code> | Physical position of the top-row 5 digit key, not a numeric keypad key. |
| [engine::KeyboardKey::Digit6](#api-engine-3a-3aKeyboardKey-3a-3aDigit6) | <code>Digit6</code> | Physical position of the top-row 6 digit key, not a numeric keypad key. |
| [engine::KeyboardKey::Digit7](#api-engine-3a-3aKeyboardKey-3a-3aDigit7) | <code>Digit7</code> | Physical position of the top-row 7 digit key, not a numeric keypad key. |
| [engine::KeyboardKey::Digit8](#api-engine-3a-3aKeyboardKey-3a-3aDigit8) | <code>Digit8</code> | Physical position of the top-row 8 digit key, not a numeric keypad key. |
| [engine::KeyboardKey::Digit9](#api-engine-3a-3aKeyboardKey-3a-3aDigit9) | <code>Digit9</code> | Physical position of the top-row 9 digit key, not a numeric keypad key. |
| [engine::KeyboardKey::End](#api-engine-3a-3aKeyboardKey-3a-3aEnd) | <code>End</code> | The End key position. |
| [engine::KeyboardKey::Enter](#api-engine-3a-3aKeyboardKey-3a-3aEnter) | <code>Enter</code> | The Enter/Return key position, commonly bound to confirmation or Start. |
| [engine::KeyboardKey::Equal](#api-engine-3a-3aKeyboardKey-3a-3aEqual) | <code>Equal</code> | The equals key, right of minus position. |
| [engine::KeyboardKey::Escape](#api-engine-3a-3aKeyboardKey-3a-3aEscape) | <code>Escape</code> | The Escape key position, commonly bound to the system Back control. |
| [engine::KeyboardKey::F1](#api-engine-3a-3aKeyboardKey-3a-3aF1) | <code>F1</code> | The F1 function key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::F10](#api-engine-3a-3aKeyboardKey-3a-3aF10) | <code>F10</code> | The F10 function key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::F11](#api-engine-3a-3aKeyboardKey-3a-3aF11) | <code>F11</code> | The F11 function key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::F12](#api-engine-3a-3aKeyboardKey-3a-3aF12) | <code>F12</code> | The F12 function key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::F2](#api-engine-3a-3aKeyboardKey-3a-3aF2) | <code>F2</code> | The F2 function key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::F3](#api-engine-3a-3aKeyboardKey-3a-3aF3) | <code>F3</code> | The F3 function key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::F4](#api-engine-3a-3aKeyboardKey-3a-3aF4) | <code>F4</code> | The F4 function key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::F5](#api-engine-3a-3aKeyboardKey-3a-3aF5) | <code>F5</code> | The F5 function key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::F6](#api-engine-3a-3aKeyboardKey-3a-3aF6) | <code>F6</code> | The F6 function key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::F7](#api-engine-3a-3aKeyboardKey-3a-3aF7) | <code>F7</code> | The F7 function key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::F8](#api-engine-3a-3aKeyboardKey-3a-3aF8) | <code>F8</code> | The F8 function key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::F9](#api-engine-3a-3aKeyboardKey-3a-3aF9) | <code>F9</code> | The F9 function key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::Home](#api-engine-3a-3aKeyboardKey-3a-3aHome) | <code>Home</code> | The Home key position. |
| [engine::KeyboardKey::Insert](#api-engine-3a-3aKeyboardKey-3a-3aInsert) | <code>Insert</code> | The Insert key position. |
| [engine::KeyboardKey::IntlBackslash](#api-engine-3a-3aKeyboardKey-3a-3aIntlBackslash) | <code>IntlBackslash</code> | The extra key next to left Shift on ISO keyboards position. |
| [engine::KeyboardKey::IntlRo](#api-engine-3a-3aKeyboardKey-3a-3aIntlRo) | <code>IntlRo</code> | The Ro key on Japanese keyboards position. |
| [engine::KeyboardKey::IntlYen](#api-engine-3a-3aKeyboardKey-3a-3aIntlYen) | <code>IntlYen</code> | The Yen key on Japanese keyboards position. |
| [engine::KeyboardKey::KeyA](#api-engine-3a-3aKeyboardKey-3a-3aKeyA) | <code>KeyA</code> | Physical position of the A letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyB](#api-engine-3a-3aKeyboardKey-3a-3aKeyB) | <code>KeyB</code> | Physical position of the B letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyC](#api-engine-3a-3aKeyboardKey-3a-3aKeyC) | <code>KeyC</code> | Physical position of the C letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyD](#api-engine-3a-3aKeyboardKey-3a-3aKeyD) | <code>KeyD</code> | Physical position of the D letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyE](#api-engine-3a-3aKeyboardKey-3a-3aKeyE) | <code>KeyE</code> | Physical position of the E letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyF](#api-engine-3a-3aKeyboardKey-3a-3aKeyF) | <code>KeyF</code> | Physical position of the F letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyG](#api-engine-3a-3aKeyboardKey-3a-3aKeyG) | <code>KeyG</code> | Physical position of the G letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyH](#api-engine-3a-3aKeyboardKey-3a-3aKeyH) | <code>KeyH</code> | Physical position of the H letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyI](#api-engine-3a-3aKeyboardKey-3a-3aKeyI) | <code>KeyI</code> | Physical position of the I letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyJ](#api-engine-3a-3aKeyboardKey-3a-3aKeyJ) | <code>KeyJ</code> | Physical position of the J letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyK](#api-engine-3a-3aKeyboardKey-3a-3aKeyK) | <code>KeyK</code> | Physical position of the K letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyL](#api-engine-3a-3aKeyboardKey-3a-3aKeyL) | <code>KeyL</code> | Physical position of the L letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyM](#api-engine-3a-3aKeyboardKey-3a-3aKeyM) | <code>KeyM</code> | Physical position of the M letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyN](#api-engine-3a-3aKeyboardKey-3a-3aKeyN) | <code>KeyN</code> | Physical position of the N letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyO](#api-engine-3a-3aKeyboardKey-3a-3aKeyO) | <code>KeyO</code> | Physical position of the O letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyP](#api-engine-3a-3aKeyboardKey-3a-3aKeyP) | <code>KeyP</code> | Physical position of the P letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyQ](#api-engine-3a-3aKeyboardKey-3a-3aKeyQ) | <code>KeyQ</code> | Physical position of the Q letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyR](#api-engine-3a-3aKeyboardKey-3a-3aKeyR) | <code>KeyR</code> | Physical position of the R letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyS](#api-engine-3a-3aKeyboardKey-3a-3aKeyS) | <code>KeyS</code> | Physical position of the S letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyT](#api-engine-3a-3aKeyboardKey-3a-3aKeyT) | <code>KeyT</code> | Physical position of the T letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyU](#api-engine-3a-3aKeyboardKey-3a-3aKeyU) | <code>KeyU</code> | Physical position of the U letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyV](#api-engine-3a-3aKeyboardKey-3a-3aKeyV) | <code>KeyV</code> | Physical position of the V letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyW](#api-engine-3a-3aKeyboardKey-3a-3aKeyW) | <code>KeyW</code> | Physical position of the W letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyX](#api-engine-3a-3aKeyboardKey-3a-3aKeyX) | <code>KeyX</code> | Physical position of the X letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyY](#api-engine-3a-3aKeyboardKey-3a-3aKeyY) | <code>KeyY</code> | Physical position of the Y letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::KeyZ](#api-engine-3a-3aKeyboardKey-3a-3aKeyZ) | <code>KeyZ</code> | Physical position of the Z letter key; it does not represent the character produced by the current layout. |
| [engine::KeyboardKey::MetaLeft](#api-engine-3a-3aKeyboardKey-3a-3aMetaLeft) | <code>MetaLeft</code> | The left Meta key (Windows, Command, or Super) position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::MetaRight](#api-engine-3a-3aKeyboardKey-3a-3aMetaRight) | <code>MetaRight</code> | The right Meta key (Windows, Command, or Super) position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::Minus](#api-engine-3a-3aKeyboardKey-3a-3aMinus) | <code>Minus</code> | The minus key, right of 0 position. |
| [engine::KeyboardKey::NumLock](#api-engine-3a-3aKeyboardKey-3a-3aNumLock) | <code>NumLock</code> | The Num Lock key position. |
| [engine::KeyboardKey::Numpad0](#api-engine-3a-3aKeyboardKey-3a-3aNumpad0) | <code>Numpad0</code> | The numpad 0 key position. |
| [engine::KeyboardKey::Numpad1](#api-engine-3a-3aKeyboardKey-3a-3aNumpad1) | <code>Numpad1</code> | The numpad 1 key position. |
| [engine::KeyboardKey::Numpad2](#api-engine-3a-3aKeyboardKey-3a-3aNumpad2) | <code>Numpad2</code> | The numpad 2 key position. |
| [engine::KeyboardKey::Numpad3](#api-engine-3a-3aKeyboardKey-3a-3aNumpad3) | <code>Numpad3</code> | The numpad 3 key position. |
| [engine::KeyboardKey::Numpad4](#api-engine-3a-3aKeyboardKey-3a-3aNumpad4) | <code>Numpad4</code> | The numpad 4 key position. |
| [engine::KeyboardKey::Numpad5](#api-engine-3a-3aKeyboardKey-3a-3aNumpad5) | <code>Numpad5</code> | The numpad 5 key position. |
| [engine::KeyboardKey::Numpad6](#api-engine-3a-3aKeyboardKey-3a-3aNumpad6) | <code>Numpad6</code> | The numpad 6 key position. |
| [engine::KeyboardKey::Numpad7](#api-engine-3a-3aKeyboardKey-3a-3aNumpad7) | <code>Numpad7</code> | The numpad 7 key position. |
| [engine::KeyboardKey::Numpad8](#api-engine-3a-3aKeyboardKey-3a-3aNumpad8) | <code>Numpad8</code> | The numpad 8 key position. |
| [engine::KeyboardKey::Numpad9](#api-engine-3a-3aKeyboardKey-3a-3aNumpad9) | <code>Numpad9</code> | The numpad 9 key position. |
| [engine::KeyboardKey::NumpadAdd](#api-engine-3a-3aKeyboardKey-3a-3aNumpadAdd) | <code>NumpadAdd</code> | The numpad plus key position. |
| [engine::KeyboardKey::NumpadDecimal](#api-engine-3a-3aKeyboardKey-3a-3aNumpadDecimal) | <code>NumpadDecimal</code> | The numpad decimal key position. |
| [engine::KeyboardKey::NumpadDivide](#api-engine-3a-3aKeyboardKey-3a-3aNumpadDivide) | <code>NumpadDivide</code> | The numpad divide key position. |
| [engine::KeyboardKey::NumpadEnter](#api-engine-3a-3aKeyboardKey-3a-3aNumpadEnter) | <code>NumpadEnter</code> | The numpad Enter key position. |
| [engine::KeyboardKey::NumpadMultiply](#api-engine-3a-3aKeyboardKey-3a-3aNumpadMultiply) | <code>NumpadMultiply</code> | The numpad multiply key position. |
| [engine::KeyboardKey::NumpadSubtract](#api-engine-3a-3aKeyboardKey-3a-3aNumpadSubtract) | <code>NumpadSubtract</code> | The numpad minus key position. |
| [engine::KeyboardKey::PageDown](#api-engine-3a-3aKeyboardKey-3a-3aPageDown) | <code>PageDown</code> | The Page Down key position. |
| [engine::KeyboardKey::PageUp](#api-engine-3a-3aKeyboardKey-3a-3aPageUp) | <code>PageUp</code> | The Page Up key position. |
| [engine::KeyboardKey::Pause](#api-engine-3a-3aKeyboardKey-3a-3aPause) | <code>Pause</code> | The Pause (Break) key position. |
| [engine::KeyboardKey::Period](#api-engine-3a-3aKeyboardKey-3a-3aPeriod) | <code>Period</code> | The period key position. |
| [engine::KeyboardKey::PrintScreen](#api-engine-3a-3aKeyboardKey-3a-3aPrintScreen) | <code>PrintScreen</code> | The Print Screen key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::Quote](#api-engine-3a-3aKeyboardKey-3a-3aQuote) | <code>Quote</code> | The quote (apostrophe) key position. |
| [engine::KeyboardKey::ScrollLock](#api-engine-3a-3aKeyboardKey-3a-3aScrollLock) | <code>ScrollLock</code> | The Scroll Lock key position. |
| [engine::KeyboardKey::Semicolon](#api-engine-3a-3aKeyboardKey-3a-3aSemicolon) | <code>Semicolon</code> | The semicolon key position. |
| [engine::KeyboardKey::ShiftLeft](#api-engine-3a-3aKeyboardKey-3a-3aShiftLeft) | <code>ShiftLeft</code> | The left Shift key position. Left and right Shift can be bound separately. |
| [engine::KeyboardKey::ShiftRight](#api-engine-3a-3aKeyboardKey-3a-3aShiftRight) | <code>ShiftRight</code> | The right Shift key position. Left and right Shift can be bound separately. |
| [engine::KeyboardKey::Slash](#api-engine-3a-3aKeyboardKey-3a-3aSlash) | <code>Slash</code> | The slash key position. |
| [engine::KeyboardKey::Space](#api-engine-3a-3aKeyboardKey-3a-3aSpace) | <code>Space</code> | The spacebar position, commonly bound to a jump or confirmation action. |
| [engine::KeyboardKey::Tab](#api-engine-3a-3aKeyboardKey-3a-3aTab) | <code>Tab</code> | The Tab key position. Browsers and operating systems may keep some combinations with it for themselves. |
| [engine::KeyboardKey::code](#api-engine-3a-3aKeyboardKey-3a-3acode) | <code>const fn code(self) -&gt; &amp;'static str</code> | The W3C `KeyboardEvent.code` name, such as `&quot;KeyA&quot;` or `&quot;ArrowLeft&quot;`: stable across layouts and engine versions. |
| [engine::KeyboardKey::from_code](#api-engine-3a-3aKeyboardKey-3a-3afrom-5fcode) | <code>fn from_code(code: &amp;str) -&gt; core::option::Option&lt;Self&gt;</code> | The key with this W3C `KeyboardEvent.code` name, if the engine supports it. |
| [engine::KeyboardKey::index](#api-engine-3a-3aKeyboardKey-3a-3aindex) | <code>const fn index(self) -&gt; usize</code> | Return the dense zero-based position in ALL, useful for per-key tables. It is not a native scan code; save bindings with code() instead. |

<a id="api-engine-3a-3aKeyboardKey-3a-3aALL"></a>

#### `engine::KeyboardKey::ALL`

```rust
const ALL: &'static [Self]
```

Implementation bounds:

```rust
impl engine::KeyboardKey
```

Every supported physical key position in dense index order, useful for inspecting declarations or building control help.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aAltLeft"></a>

#### `engine::KeyboardKey::AltLeft`

```rust
AltLeft
```

The left Alt (Option) key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aAltRight"></a>

#### `engine::KeyboardKey::AltRight`

```rust
AltRight
```

The right Alt (AltGr, Option) key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aArrowDown"></a>

#### `engine::KeyboardKey::ArrowDown`

```rust
ArrowDown
```

The down arrow key position. Map it to a portable player direction or another declared control.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aArrowLeft"></a>

#### `engine::KeyboardKey::ArrowLeft`

```rust
ArrowLeft
```

The left arrow key position. Map it to a portable player direction or another declared control.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aArrowRight"></a>

#### `engine::KeyboardKey::ArrowRight`

```rust
ArrowRight
```

The right arrow key position. Map it to a portable player direction or another declared control.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aArrowUp"></a>

#### `engine::KeyboardKey::ArrowUp`

```rust
ArrowUp
```

The up arrow key position. Map it to a portable player direction or another declared control.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aBackquote"></a>

#### `engine::KeyboardKey::Backquote`

```rust
Backquote
```

The backquote (`~`) key, left of 1 on US layouts position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aBackslash"></a>

#### `engine::KeyboardKey::Backslash`

```rust
Backslash
```

The backslash key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aBackspace"></a>

#### `engine::KeyboardKey::Backspace`

```rust
Backspace
```

The Backspace key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aBracketLeft"></a>

#### `engine::KeyboardKey::BracketLeft`

```rust
BracketLeft
```

The left bracket key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aBracketRight"></a>

#### `engine::KeyboardKey::BracketRight`

```rust
BracketRight
```

The right bracket key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aCOUNT"></a>

#### `engine::KeyboardKey::COUNT`

```rust
const COUNT: usize
```

Implementation bounds:

```rust
impl engine::KeyboardKey
```

Number of physical key positions supported by this vocabulary. It is not a platform scan-code range.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aCapsLock"></a>

#### `engine::KeyboardKey::CapsLock`

```rust
CapsLock
```

The Caps Lock key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aComma"></a>

#### `engine::KeyboardKey::Comma`

```rust
Comma
```

The comma key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aContextMenu"></a>

#### `engine::KeyboardKey::ContextMenu`

```rust
ContextMenu
```

The context menu key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aControlLeft"></a>

#### `engine::KeyboardKey::ControlLeft`

```rust
ControlLeft
```

The left Control key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aControlRight"></a>

#### `engine::KeyboardKey::ControlRight`

```rust
ControlRight
```

The right Control key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDelete"></a>

#### `engine::KeyboardKey::Delete`

```rust
Delete
```

The Delete (forward delete) key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit0"></a>

#### `engine::KeyboardKey::Digit0`

```rust
Digit0
```

Physical position of the top-row 0 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit1"></a>

#### `engine::KeyboardKey::Digit1`

```rust
Digit1
```

Physical position of the top-row 1 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit2"></a>

#### `engine::KeyboardKey::Digit2`

```rust
Digit2
```

Physical position of the top-row 2 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit3"></a>

#### `engine::KeyboardKey::Digit3`

```rust
Digit3
```

Physical position of the top-row 3 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit4"></a>

#### `engine::KeyboardKey::Digit4`

```rust
Digit4
```

Physical position of the top-row 4 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit5"></a>

#### `engine::KeyboardKey::Digit5`

```rust
Digit5
```

Physical position of the top-row 5 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit6"></a>

#### `engine::KeyboardKey::Digit6`

```rust
Digit6
```

Physical position of the top-row 6 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit7"></a>

#### `engine::KeyboardKey::Digit7`

```rust
Digit7
```

Physical position of the top-row 7 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit8"></a>

#### `engine::KeyboardKey::Digit8`

```rust
Digit8
```

Physical position of the top-row 8 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit9"></a>

#### `engine::KeyboardKey::Digit9`

```rust
Digit9
```

Physical position of the top-row 9 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aEnd"></a>

#### `engine::KeyboardKey::End`

```rust
End
```

The End key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aEnter"></a>

#### `engine::KeyboardKey::Enter`

```rust
Enter
```

The Enter/Return key position, commonly bound to confirmation or Start.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aEqual"></a>

#### `engine::KeyboardKey::Equal`

```rust
Equal
```

The equals key, right of minus position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aEscape"></a>

#### `engine::KeyboardKey::Escape`

```rust
Escape
```

The Escape key position, commonly bound to the system Back control.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aF1"></a>

#### `engine::KeyboardKey::F1`

```rust
F1
```

The F1 function key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aF10"></a>

#### `engine::KeyboardKey::F10`

```rust
F10
```

The F10 function key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aF11"></a>

#### `engine::KeyboardKey::F11`

```rust
F11
```

The F11 function key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aF12"></a>

#### `engine::KeyboardKey::F12`

```rust
F12
```

The F12 function key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aF2"></a>

#### `engine::KeyboardKey::F2`

```rust
F2
```

The F2 function key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aF3"></a>

#### `engine::KeyboardKey::F3`

```rust
F3
```

The F3 function key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aF4"></a>

#### `engine::KeyboardKey::F4`

```rust
F4
```

The F4 function key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aF5"></a>

#### `engine::KeyboardKey::F5`

```rust
F5
```

The F5 function key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aF6"></a>

#### `engine::KeyboardKey::F6`

```rust
F6
```

The F6 function key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aF7"></a>

#### `engine::KeyboardKey::F7`

```rust
F7
```

The F7 function key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aF8"></a>

#### `engine::KeyboardKey::F8`

```rust
F8
```

The F8 function key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aF9"></a>

#### `engine::KeyboardKey::F9`

```rust
F9
```

The F9 function key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aHome"></a>

#### `engine::KeyboardKey::Home`

```rust
Home
```

The Home key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aInsert"></a>

#### `engine::KeyboardKey::Insert`

```rust
Insert
```

The Insert key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aIntlBackslash"></a>

#### `engine::KeyboardKey::IntlBackslash`

```rust
IntlBackslash
```

The extra key next to left Shift on ISO keyboards position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aIntlRo"></a>

#### `engine::KeyboardKey::IntlRo`

```rust
IntlRo
```

The Ro key on Japanese keyboards position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aIntlYen"></a>

#### `engine::KeyboardKey::IntlYen`

```rust
IntlYen
```

The Yen key on Japanese keyboards position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyA"></a>

#### `engine::KeyboardKey::KeyA`

```rust
KeyA
```

Physical position of the A letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyB"></a>

#### `engine::KeyboardKey::KeyB`

```rust
KeyB
```

Physical position of the B letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyC"></a>

#### `engine::KeyboardKey::KeyC`

```rust
KeyC
```

Physical position of the C letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyD"></a>

#### `engine::KeyboardKey::KeyD`

```rust
KeyD
```

Physical position of the D letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyE"></a>

#### `engine::KeyboardKey::KeyE`

```rust
KeyE
```

Physical position of the E letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyF"></a>

#### `engine::KeyboardKey::KeyF`

```rust
KeyF
```

Physical position of the F letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyG"></a>

#### `engine::KeyboardKey::KeyG`

```rust
KeyG
```

Physical position of the G letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyH"></a>

#### `engine::KeyboardKey::KeyH`

```rust
KeyH
```

Physical position of the H letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyI"></a>

#### `engine::KeyboardKey::KeyI`

```rust
KeyI
```

Physical position of the I letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyJ"></a>

#### `engine::KeyboardKey::KeyJ`

```rust
KeyJ
```

Physical position of the J letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyK"></a>

#### `engine::KeyboardKey::KeyK`

```rust
KeyK
```

Physical position of the K letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyL"></a>

#### `engine::KeyboardKey::KeyL`

```rust
KeyL
```

Physical position of the L letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyM"></a>

#### `engine::KeyboardKey::KeyM`

```rust
KeyM
```

Physical position of the M letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyN"></a>

#### `engine::KeyboardKey::KeyN`

```rust
KeyN
```

Physical position of the N letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyO"></a>

#### `engine::KeyboardKey::KeyO`

```rust
KeyO
```

Physical position of the O letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyP"></a>

#### `engine::KeyboardKey::KeyP`

```rust
KeyP
```

Physical position of the P letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyQ"></a>

#### `engine::KeyboardKey::KeyQ`

```rust
KeyQ
```

Physical position of the Q letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyR"></a>

#### `engine::KeyboardKey::KeyR`

```rust
KeyR
```

Physical position of the R letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyS"></a>

#### `engine::KeyboardKey::KeyS`

```rust
KeyS
```

Physical position of the S letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyT"></a>

#### `engine::KeyboardKey::KeyT`

```rust
KeyT
```

Physical position of the T letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyU"></a>

#### `engine::KeyboardKey::KeyU`

```rust
KeyU
```

Physical position of the U letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyV"></a>

#### `engine::KeyboardKey::KeyV`

```rust
KeyV
```

Physical position of the V letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyW"></a>

#### `engine::KeyboardKey::KeyW`

```rust
KeyW
```

Physical position of the W letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyX"></a>

#### `engine::KeyboardKey::KeyX`

```rust
KeyX
```

Physical position of the X letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyY"></a>

#### `engine::KeyboardKey::KeyY`

```rust
KeyY
```

Physical position of the Y letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyZ"></a>

#### `engine::KeyboardKey::KeyZ`

```rust
KeyZ
```

Physical position of the Z letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aMetaLeft"></a>

#### `engine::KeyboardKey::MetaLeft`

```rust
MetaLeft
```

The left Meta key (Windows, Command, or Super) position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aMetaRight"></a>

#### `engine::KeyboardKey::MetaRight`

```rust
MetaRight
```

The right Meta key (Windows, Command, or Super) position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aMinus"></a>

#### `engine::KeyboardKey::Minus`

```rust
Minus
```

The minus key, right of 0 position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumLock"></a>

#### `engine::KeyboardKey::NumLock`

```rust
NumLock
```

The Num Lock key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpad0"></a>

#### `engine::KeyboardKey::Numpad0`

```rust
Numpad0
```

The numpad 0 key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpad1"></a>

#### `engine::KeyboardKey::Numpad1`

```rust
Numpad1
```

The numpad 1 key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpad2"></a>

#### `engine::KeyboardKey::Numpad2`

```rust
Numpad2
```

The numpad 2 key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpad3"></a>

#### `engine::KeyboardKey::Numpad3`

```rust
Numpad3
```

The numpad 3 key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpad4"></a>

#### `engine::KeyboardKey::Numpad4`

```rust
Numpad4
```

The numpad 4 key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpad5"></a>

#### `engine::KeyboardKey::Numpad5`

```rust
Numpad5
```

The numpad 5 key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpad6"></a>

#### `engine::KeyboardKey::Numpad6`

```rust
Numpad6
```

The numpad 6 key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpad7"></a>

#### `engine::KeyboardKey::Numpad7`

```rust
Numpad7
```

The numpad 7 key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpad8"></a>

#### `engine::KeyboardKey::Numpad8`

```rust
Numpad8
```

The numpad 8 key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpad9"></a>

#### `engine::KeyboardKey::Numpad9`

```rust
Numpad9
```

The numpad 9 key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpadAdd"></a>

#### `engine::KeyboardKey::NumpadAdd`

```rust
NumpadAdd
```

The numpad plus key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpadDecimal"></a>

#### `engine::KeyboardKey::NumpadDecimal`

```rust
NumpadDecimal
```

The numpad decimal key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpadDivide"></a>

#### `engine::KeyboardKey::NumpadDivide`

```rust
NumpadDivide
```

The numpad divide key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpadEnter"></a>

#### `engine::KeyboardKey::NumpadEnter`

```rust
NumpadEnter
```

The numpad Enter key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpadMultiply"></a>

#### `engine::KeyboardKey::NumpadMultiply`

```rust
NumpadMultiply
```

The numpad multiply key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aNumpadSubtract"></a>

#### `engine::KeyboardKey::NumpadSubtract`

```rust
NumpadSubtract
```

The numpad minus key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aPageDown"></a>

#### `engine::KeyboardKey::PageDown`

```rust
PageDown
```

The Page Down key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aPageUp"></a>

#### `engine::KeyboardKey::PageUp`

```rust
PageUp
```

The Page Up key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aPause"></a>

#### `engine::KeyboardKey::Pause`

```rust
Pause
```

The Pause (Break) key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aPeriod"></a>

#### `engine::KeyboardKey::Period`

```rust
Period
```

The period key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aPrintScreen"></a>

#### `engine::KeyboardKey::PrintScreen`

```rust
PrintScreen
```

The Print Screen key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aQuote"></a>

#### `engine::KeyboardKey::Quote`

```rust
Quote
```

The quote (apostrophe) key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aScrollLock"></a>

#### `engine::KeyboardKey::ScrollLock`

```rust
ScrollLock
```

The Scroll Lock key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aSemicolon"></a>

#### `engine::KeyboardKey::Semicolon`

```rust
Semicolon
```

The semicolon key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aShiftLeft"></a>

#### `engine::KeyboardKey::ShiftLeft`

```rust
ShiftLeft
```

The left Shift key position. Left and right Shift can be bound separately.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aShiftRight"></a>

#### `engine::KeyboardKey::ShiftRight`

```rust
ShiftRight
```

The right Shift key position. Left and right Shift can be bound separately.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aSlash"></a>

#### `engine::KeyboardKey::Slash`

```rust
Slash
```

The slash key position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aSpace"></a>

#### `engine::KeyboardKey::Space`

```rust
Space
```

The spacebar position, commonly bound to a jump or confirmation action.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aTab"></a>

#### `engine::KeyboardKey::Tab`

```rust
Tab
```

The Tab key position. Browsers and operating systems may keep some combinations with it for themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3acode"></a>

#### `engine::KeyboardKey::code`

```rust
const fn code(self) -> &'static str
```

Implementation bounds:

```rust
impl engine::KeyboardKey
```

The W3C `KeyboardEvent.code` name, such as `"KeyA"` or
`"ArrowLeft"`: stable across layouts and engine versions.

The W3C KeyboardEvent.code name, such as KeyA or ArrowLeft. Stable across layouts and engine versions, so it suits saved bindings.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3afrom-5fcode"></a>

#### `engine::KeyboardKey::from_code`

```rust
fn from_code(code: &str) -> core::option::Option<Self>
```

Implementation bounds:

```rust
impl engine::KeyboardKey
```

The key with this W3C `KeyboardEvent.code` name, if the engine
supports it.

Look up a key by its W3C KeyboardEvent.code name, for example when loading saved bindings. Returns None for names the engine does not support.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L42)

<a id="api-engine-3a-3aKeyboardKey-3a-3aindex"></a>

#### `engine::KeyboardKey::index`

```rust
const fn index(self) -> usize
```

Implementation bounds:

```rust
impl engine::KeyboardKey
```

Return the dense zero-based position in ALL, useful for per-key tables. It is not a native scan code; save bindings with code() instead.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard_key.rs#L153)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::KeyboardKey
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::KeyboardKey
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::KeyboardKey
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::KeyboardKey
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::KeyboardKey
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::KeyboardKey
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::KeyboardKey
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::KeyboardKey
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::KeyboardKey
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::KeyboardKey
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::KeyboardKey
```

```rust
impl<Q, K> equivalent::Equivalent<K> for Q where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for T where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for T where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for T where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for T where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for T where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for T
```

</details>



## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
