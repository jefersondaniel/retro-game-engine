+++
title = "KeyboardKey"
[extra]
generated_by = "docs-generator"
+++

Name physical keyboard positions when defining the game’s default controls. `KeyA` denotes the A-position key in the portable mapping, not the character produced by the current keyboard layout. This is suitable for controls that should stay under the same fingers.

The supported vocabulary includes arrows, letter and digit positions, Enter, Escape, Space, and left/right Shift. It intentionally does not cover text input, arbitrary platform key codes, or every keyboard key. Unsupported positions should not be invented in a binding.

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L87)

Available in the checked configurations: android, libretro, native, wasm.

Portable physical keyboard positions supported by host keyboard mapping.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::KeyboardKey::ALL](#api-engine-3a-3aKeyboardKey-3a-3aALL) | <code>const ALL: [Self; 45]</code> | Every supported physical key position in dense index order, useful for inspecting declarations or building control help. |
| [engine::KeyboardKey::ArrowDown](#api-engine-3a-3aKeyboardKey-3a-3aArrowDown) | <code>ArrowDown</code> | The down arrow key position. Map it to a portable player direction or another declared control. |
| [engine::KeyboardKey::ArrowLeft](#api-engine-3a-3aKeyboardKey-3a-3aArrowLeft) | <code>ArrowLeft</code> | The left arrow key position. Map it to a portable player direction or another declared control. |
| [engine::KeyboardKey::ArrowRight](#api-engine-3a-3aKeyboardKey-3a-3aArrowRight) | <code>ArrowRight</code> | The right arrow key position. Map it to a portable player direction or another declared control. |
| [engine::KeyboardKey::ArrowUp](#api-engine-3a-3aKeyboardKey-3a-3aArrowUp) | <code>ArrowUp</code> | The up arrow key position. Map it to a portable player direction or another declared control. |
| [engine::KeyboardKey::COUNT](#api-engine-3a-3aKeyboardKey-3a-3aCOUNT) | <code>const COUNT: usize = 45</code> | Number of physical key positions supported by this vocabulary. It is not a platform scan-code range. |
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
| [engine::KeyboardKey::Enter](#api-engine-3a-3aKeyboardKey-3a-3aEnter) | <code>Enter</code> | The Enter/Return key position, commonly bound to confirmation or Start. |
| [engine::KeyboardKey::Escape](#api-engine-3a-3aKeyboardKey-3a-3aEscape) | <code>Escape</code> | The Escape key position, commonly bound to the system Back control. |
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
| [engine::KeyboardKey::ShiftLeft](#api-engine-3a-3aKeyboardKey-3a-3aShiftLeft) | <code>ShiftLeft</code> | The left Shift key position. Left and right Shift can be bound separately. |
| [engine::KeyboardKey::ShiftRight](#api-engine-3a-3aKeyboardKey-3a-3aShiftRight) | <code>ShiftRight</code> | The right Shift key position. Left and right Shift can be bound separately. |
| [engine::KeyboardKey::Space](#api-engine-3a-3aKeyboardKey-3a-3aSpace) | <code>Space</code> | The spacebar position, commonly bound to a jump or confirmation action. |
| [engine::KeyboardKey::index](#api-engine-3a-3aKeyboardKey-3a-3aindex) | <code>const fn index(self) -&gt; usize</code> | Return the dense zero-based position in ALL. Do not treat it as a native scan code or persisted cross-version binding format. |

<a id="api-engine-3a-3aKeyboardKey-3a-3aALL"></a>

#### `engine::KeyboardKey::ALL`

```rust
const ALL: [Self; 45]
```

Implementation bounds:

```rust
impl engine::KeyboardKey
```

Every supported physical key position in dense index order, useful for inspecting declarations or building control help.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L137)

<a id="api-engine-3a-3aKeyboardKey-3a-3aArrowDown"></a>

#### `engine::KeyboardKey::ArrowDown`

```rust
ArrowDown
```

The down arrow key position. Map it to a portable player direction or another declared control.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L89)

<a id="api-engine-3a-3aKeyboardKey-3a-3aArrowLeft"></a>

#### `engine::KeyboardKey::ArrowLeft`

```rust
ArrowLeft
```

The left arrow key position. Map it to a portable player direction or another declared control.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L90)

<a id="api-engine-3a-3aKeyboardKey-3a-3aArrowRight"></a>

#### `engine::KeyboardKey::ArrowRight`

```rust
ArrowRight
```

The right arrow key position. Map it to a portable player direction or another declared control.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L91)

<a id="api-engine-3a-3aKeyboardKey-3a-3aArrowUp"></a>

#### `engine::KeyboardKey::ArrowUp`

```rust
ArrowUp
```

The up arrow key position. Map it to a portable player direction or another declared control.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L88)

<a id="api-engine-3a-3aKeyboardKey-3a-3aCOUNT"></a>

#### `engine::KeyboardKey::COUNT`

```rust
const COUNT: usize = 45
```

Implementation bounds:

```rust
impl engine::KeyboardKey
```

Number of physical key positions supported by this vocabulary. It is not a platform scan-code range.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L136)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit0"></a>

#### `engine::KeyboardKey::Digit0`

```rust
Digit0
```

Physical position of the top-row 0 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L118)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit1"></a>

#### `engine::KeyboardKey::Digit1`

```rust
Digit1
```

Physical position of the top-row 1 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L119)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit2"></a>

#### `engine::KeyboardKey::Digit2`

```rust
Digit2
```

Physical position of the top-row 2 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L120)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit3"></a>

#### `engine::KeyboardKey::Digit3`

```rust
Digit3
```

Physical position of the top-row 3 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L121)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit4"></a>

#### `engine::KeyboardKey::Digit4`

```rust
Digit4
```

Physical position of the top-row 4 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L122)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit5"></a>

#### `engine::KeyboardKey::Digit5`

```rust
Digit5
```

Physical position of the top-row 5 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L123)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit6"></a>

#### `engine::KeyboardKey::Digit6`

```rust
Digit6
```

Physical position of the top-row 6 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L124)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit7"></a>

#### `engine::KeyboardKey::Digit7`

```rust
Digit7
```

Physical position of the top-row 7 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L125)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit8"></a>

#### `engine::KeyboardKey::Digit8`

```rust
Digit8
```

Physical position of the top-row 8 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L126)

<a id="api-engine-3a-3aKeyboardKey-3a-3aDigit9"></a>

#### `engine::KeyboardKey::Digit9`

```rust
Digit9
```

Physical position of the top-row 9 digit key, not a numeric keypad key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L127)

<a id="api-engine-3a-3aKeyboardKey-3a-3aEnter"></a>

#### `engine::KeyboardKey::Enter`

```rust
Enter
```

The Enter/Return key position, commonly bound to confirmation or Start.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L128)

<a id="api-engine-3a-3aKeyboardKey-3a-3aEscape"></a>

#### `engine::KeyboardKey::Escape`

```rust
Escape
```

The Escape key position, commonly bound to the system Back control.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L129)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyA"></a>

#### `engine::KeyboardKey::KeyA`

```rust
KeyA
```

Physical position of the A letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L92)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyB"></a>

#### `engine::KeyboardKey::KeyB`

```rust
KeyB
```

Physical position of the B letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L93)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyC"></a>

#### `engine::KeyboardKey::KeyC`

```rust
KeyC
```

Physical position of the C letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L94)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyD"></a>

#### `engine::KeyboardKey::KeyD`

```rust
KeyD
```

Physical position of the D letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L95)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyE"></a>

#### `engine::KeyboardKey::KeyE`

```rust
KeyE
```

Physical position of the E letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L96)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyF"></a>

#### `engine::KeyboardKey::KeyF`

```rust
KeyF
```

Physical position of the F letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L97)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyG"></a>

#### `engine::KeyboardKey::KeyG`

```rust
KeyG
```

Physical position of the G letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L98)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyH"></a>

#### `engine::KeyboardKey::KeyH`

```rust
KeyH
```

Physical position of the H letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L99)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyI"></a>

#### `engine::KeyboardKey::KeyI`

```rust
KeyI
```

Physical position of the I letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L100)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyJ"></a>

#### `engine::KeyboardKey::KeyJ`

```rust
KeyJ
```

Physical position of the J letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L101)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyK"></a>

#### `engine::KeyboardKey::KeyK`

```rust
KeyK
```

Physical position of the K letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L102)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyL"></a>

#### `engine::KeyboardKey::KeyL`

```rust
KeyL
```

Physical position of the L letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L103)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyM"></a>

#### `engine::KeyboardKey::KeyM`

```rust
KeyM
```

Physical position of the M letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L104)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyN"></a>

#### `engine::KeyboardKey::KeyN`

```rust
KeyN
```

Physical position of the N letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L105)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyO"></a>

#### `engine::KeyboardKey::KeyO`

```rust
KeyO
```

Physical position of the O letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L106)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyP"></a>

#### `engine::KeyboardKey::KeyP`

```rust
KeyP
```

Physical position of the P letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L107)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyQ"></a>

#### `engine::KeyboardKey::KeyQ`

```rust
KeyQ
```

Physical position of the Q letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L108)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyR"></a>

#### `engine::KeyboardKey::KeyR`

```rust
KeyR
```

Physical position of the R letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L109)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyS"></a>

#### `engine::KeyboardKey::KeyS`

```rust
KeyS
```

Physical position of the S letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L110)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyT"></a>

#### `engine::KeyboardKey::KeyT`

```rust
KeyT
```

Physical position of the T letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L111)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyU"></a>

#### `engine::KeyboardKey::KeyU`

```rust
KeyU
```

Physical position of the U letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L112)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyV"></a>

#### `engine::KeyboardKey::KeyV`

```rust
KeyV
```

Physical position of the V letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L113)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyW"></a>

#### `engine::KeyboardKey::KeyW`

```rust
KeyW
```

Physical position of the W letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L114)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyX"></a>

#### `engine::KeyboardKey::KeyX`

```rust
KeyX
```

Physical position of the X letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L115)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyY"></a>

#### `engine::KeyboardKey::KeyY`

```rust
KeyY
```

Physical position of the Y letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L116)

<a id="api-engine-3a-3aKeyboardKey-3a-3aKeyZ"></a>

#### `engine::KeyboardKey::KeyZ`

```rust
KeyZ
```

Physical position of the Z letter key; it does not represent the character produced by the current layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L117)

<a id="api-engine-3a-3aKeyboardKey-3a-3aShiftLeft"></a>

#### `engine::KeyboardKey::ShiftLeft`

```rust
ShiftLeft
```

The left Shift key position. Left and right Shift can be bound separately.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L131)

<a id="api-engine-3a-3aKeyboardKey-3a-3aShiftRight"></a>

#### `engine::KeyboardKey::ShiftRight`

```rust
ShiftRight
```

The right Shift key position. Left and right Shift can be bound separately.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L132)

<a id="api-engine-3a-3aKeyboardKey-3a-3aSpace"></a>

#### `engine::KeyboardKey::Space`

```rust
Space
```

The spacebar position, commonly bound to a jump or confirmation action.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L130)

<a id="api-engine-3a-3aKeyboardKey-3a-3aindex"></a>

#### `engine::KeyboardKey::index`

```rust
const fn index(self) -> usize
```

Implementation bounds:

```rust
impl engine::KeyboardKey
```

Return the dense zero-based position in ALL. Do not treat it as a native scan code or persisted cross-version binding format.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L185)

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
impl<Q, K> equivalent::Equivalent<K> for engine::KeyboardKey where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::KeyboardKey where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::KeyboardKey where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::KeyboardKey where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::KeyboardKey where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::KeyboardKey where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::KeyboardKey where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::KeyboardKey where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::KeyboardKey
```

</details>



## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
