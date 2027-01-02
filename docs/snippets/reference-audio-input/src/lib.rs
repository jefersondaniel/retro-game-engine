//! Checked audio and input examples for the construct reference.
//! These helpers use the public game facade; host device setup belongs elsewhere.

use engine::prelude::*;

// ANCHOR: audio_voice
pub fn audio_voice(ctx: &mut FrameContext<'_>, sound: Sound) -> engine::Result<PlaybackHandle> {
    ctx.audio.play(sound, PlayParams::default().volume(0.7))
}
// ANCHOR_END: audio_voice

// ANCHOR: audio_config
pub fn audio_config() -> AudioConfig {
    AudioConfig {
        sample_rate: 48_000,
        channels: 2,
    }
}
// ANCHOR_END: audio_config

// ANCHOR: audio_group
pub fn audio_group(ctx: &mut FrameContext<'_>, sound: Sound) -> engine::Result<AudioGroupId> {
    let group = ctx.audio.create_group()?;
    ctx.audio.set_group_volume(group, 0.5)?;
    ctx.audio.play(sound, PlayParams::default().group(group))?;
    Ok(group)
}
// ANCHOR_END: audio_group

// ANCHOR: decoded_pcm
pub fn decoded_pcm() -> anyhow::Result<DecodedPcm> {
    // One tenth of a second of stereo silence.
    DecodedPcm::new(48_000, 2, vec![0; 4_800 * 2])
}
// ANCHOR_END: decoded_pcm

// ANCHOR: loop_region
pub fn loop_region() -> engine::Result<PlayParams> {
    // Loop points in sample frames; `LoopRegion::seconds(4.2..38.6)` is the
    // same region in seconds for a 44.1 kHz sound, and `185_220..` would loop
    // through the end of the sound.
    let region = LoopRegion::frames(185_220..1_702_260)?;
    Ok(PlayParams::default().loop_region(region))
}
// ANCHOR_END: loop_region

// ANCHOR: play_params
pub fn play_params() -> PlayParams {
    PlayParams::default().volume(0.6).pan(-0.25).pitch(1.05)
}
// ANCHOR_END: play_params

// ANCHOR: playback_handle
pub fn pause_voice(ctx: &mut FrameContext<'_>, voice: PlaybackHandle) -> engine::Result<()> {
    ctx.audio.pause(voice)?;
    Ok(())
}
// ANCHOR_END: playback_handle

// ANCHOR: playback_status
/// Ignore another press while the previous request is still alive.
pub fn play_unless_busy(
    ctx: &mut FrameContext<'_>,
    slot: &mut Option<PlaybackHandle>,
    sound: Sound,
) -> engine::Result<()> {
    if slot.is_some_and(|voice| ctx.audio.playback_status(voice).is_alive()) {
        return Ok(());
    }
    *slot = Some(ctx.audio.play(sound, PlayParams::default())?);
    Ok(())
}
// ANCHOR_END: playback_status

// ANCHOR: pcm_stream_config
/// Pushes as much of a 440 Hz sine tone as the stream can take this frame.
pub fn top_up_tone(
    ctx: &mut FrameContext<'_>,
    stream: Sound,
    phase: &mut f32,
    samples: &mut Vec<i16>,
) -> anyhow::Result<()> {
    let free = ctx.audio.pcm_stream_free_frames(stream)?;
    samples.clear();
    for _ in 0..free {
        samples.push(((*phase * std::f32::consts::TAU).sin() * 8_000.0) as i16);
        *phase = (*phase + 440.0 / 22_050.0).fract();
    }
    ctx.audio.push_pcm(stream, samples)?;
    Ok(())
}

pub fn start_tone(ctx: &mut FrameContext<'_>) -> anyhow::Result<Sound> {
    let stream = ctx
        .audio
        .create_pcm_stream(PcmStreamConfig::new(22_050, 1).buffer_seconds(0.1))?;
    ctx.audio.play(stream, PlayParams::default().volume(0.3))?;
    Ok(stream)
}
// ANCHOR_END: pcm_stream_config

// ANCHOR: sound
/// Whether the sound has loaded. A failed load is an error, so a loading
/// screen does not wait for it forever.
pub fn sound_ready(ctx: &mut FrameContext<'_>, sound: Sound) -> engine::Result<bool> {
    if let Some(error) = ctx.audio.sound_error(sound)? {
        anyhow::bail!("sound failed to load: {error}");
    }
    Ok(ctx.audio.sound_status(sound)? == ResourceStatus::Ready)
}
// ANCHOR_END: sound

// ANCHOR: sound_data
pub fn sound_data() -> anyhow::Result<engine::SoundData> {
    let pcm = DecodedPcm::new(48_000, 1, vec![0; 4_800])?;
    Ok(engine::SoundData::pcm(pcm))
}
// ANCHOR_END: sound_data

// ANCHOR: sound_payload
pub fn sound_payload(ctx: &mut FrameContext<'_>) -> anyhow::Result<Sound> {
    let pcm = DecodedPcm::new(48_000, 1, vec![0; 4_800])?;
    ctx.audio.create_sound(SoundPayload::Pcm(pcm))
}
// ANCHOR_END: sound_payload

// ANCHOR: two-player-config
const MOVE_LEFT: &str = "move_left";
const JUMP: &str = "jump";

const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
    KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back),
];

const ACTIONS: &[ActionBinding] = &[
    ActionBinding::player(MOVE_LEFT, PlayerId::P1, PlayerButton::Left),
    ActionBinding::player(JUMP, PlayerId::P1, PlayerButton::A),
    ActionBinding::player(JUMP, PlayerId::P2, PlayerButton::A),
];

pub fn two_player_config() -> GameConfig {
    GameConfig {
        input: InputConfig::default()
            .with_player_count(2)
            .with_keyboard(KEYS)
            .with_actions(ACTIONS),
        ..GameConfig::default()
    }
}
// ANCHOR_END: two-player-config

// ANCHOR: read-buttons
pub fn read_buttons(ctx: &FrameContext<'_>, x: &mut f32, jumps: &mut u32) {
    let p1 = ctx.input.players().p1();
    if p1.left().is_down() {
        *x -= 100.0 * ctx.dt.as_secs_f32();
    }
    if p1.a().pressed() {
        *jumps += 1;
    }
    if p1.a().released() {
        engine::log::info!("P1 released Jump");
    }
    if ctx.input.action(JUMP).pressed() {
        engine::log::info!("Shared jump");
    }
}
// ANCHOR_END: read-buttons

// ANCHOR: sequence-check
pub fn command(
    ctx: &FrameContext<'_>,
    recent: &mut Vec<(PlayerButton, std::time::Duration)>,
) -> bool {
    match_presses(
        ctx.input.control_events(),
        ctx.input.control_events_overflowed(),
        recent,
    )
}

fn match_presses(
    events: &[ControlEvent],
    overflowed: bool,
    recent: &mut Vec<(PlayerButton, std::time::Duration)>,
) -> bool {
    use std::time::Duration;
    const MOVE: [PlayerButton; 3] = [PlayerButton::Left, PlayerButton::A, PlayerButton::Left];
    if overflowed {
        recent.clear();
        return false;
    }
    let mut matched = false;
    for event in events {
        if let ControlEventKind::Player {
            player: PlayerId::P1,
            button,
            down: true,
        } = event.kind
        {
            recent.push((button, event.time));
            if recent.len() == 3 {
                let elapsed = event.time.saturating_sub(recent[0].1);
                if elapsed <= Duration::from_millis(500)
                    && recent.iter().map(|(button, _)| *button).eq(MOVE)
                {
                    matched = true;
                    recent.clear();
                } else {
                    recent.remove(0);
                }
            }
        }
    }
    matched
}
// ANCHOR_END: sequence-check

// ANCHOR: input_config
pub fn input_config() -> InputConfig {
    const KEYS: &[KeyboardBinding] = &[KeyboardBinding::player(
        KeyboardKey::Space,
        PlayerId::P1,
        PlayerButton::A,
    )];
    const ACTIONS: &[ActionBinding] =
        &[ActionBinding::player("jump", PlayerId::P1, PlayerButton::A)];
    InputConfig::default()
        .with_keyboard(KEYS)
        .with_actions(ACTIONS)
}
// ANCHOR_END: input_config

// ANCHOR: keyboard_binding
pub fn keyboard_binding() -> KeyboardBinding {
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A)
}
// ANCHOR_END: keyboard_binding

// ANCHOR: action_binding
pub fn action_binding() -> ActionBinding {
    ActionBinding::player("jump", PlayerId::P1, PlayerButton::A)
}
// ANCHOR_END: action_binding

// ANCHOR: button_state
pub fn button_state(ctx: &FrameContext<'_>) -> bool {
    ctx.input.players().p1().a().pressed()
}
// ANCHOR_END: button_state

// ANCHOR: sampled_inputs
pub fn sampled_inputs(ctx: &FrameContext<'_>) -> bool {
    let moving_right = ctx.input.players().p1().right().is_down();
    let back_pressed = ctx.input.system().back().pressed();
    moving_right && !back_pressed
}
// ANCHOR_END: sampled_inputs

// ANCHOR: player_id
pub fn player_id(ctx: &FrameContext<'_>, slot: usize) -> bool {
    ctx.input
        .players()
        .player(PlayerId::from_index(slot))
        .is_some_and(|player| player.start().pressed())
}
// ANCHOR_END: player_id

// ANCHOR: player_input_set
pub fn player_input_set(ctx: &FrameContext<'_>) -> usize {
    ctx.input
        .players()
        .iter()
        .filter(|(_, player)| player.start().pressed())
        .count()
}
// ANCHOR_END: player_input_set

// ANCHOR: player_input_snapshot
pub fn player_input_snapshot(ctx: &FrameContext<'_>) -> f32 {
    let player = ctx.input.players().p1();
    f32::from(player.right().is_down()) - f32::from(player.left().is_down())
}
// ANCHOR_END: player_input_snapshot

// ANCHOR: held-pointer
pub fn held_pointer(ctx: &FrameContext<'_>) -> Option<Vec2> {
    let pointer = ctx.input.pointer();
    if pointer.primary().is_down() {
        pointer.position()
    } else {
        None
    }
}
// ANCHOR_END: held-pointer

// ANCHOR: pointer_input_snapshot
pub fn pointer_input_snapshot(ctx: &FrameContext<'_>) -> Option<Vec2> {
    let pointer = ctx.input.pointer();
    if pointer.primary().pressed() {
        pointer.position()
    } else {
        None
    }
}
// ANCHOR_END: pointer_input_snapshot

// ANCHOR: system_input_snapshot
pub fn system_input_snapshot(ctx: &FrameContext<'_>) -> bool {
    ctx.input.system().menu().pressed()
}
// ANCHOR_END: system_input_snapshot

// ANCHOR: action_input_snapshot
pub fn action_input_snapshot(actions: &engine::ActionInputSnapshot) -> bool {
    actions.action("confirm").pressed()
}
// ANCHOR_END: action_input_snapshot

// ANCHOR: keyboard_key
pub fn keyboard_key() -> KeyboardBinding {
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right)
}
// ANCHOR_END: keyboard_key

// ANCHOR: keyboard_snapshot
/// "Press a key" capture: the first key pressed this frame, bound or not.
pub fn captured_key(ctx: &FrameContext<'_>) -> Option<KeyboardKey> {
    ctx.input.keyboard().pressed_keys().next()
}
// ANCHOR_END: keyboard_snapshot

// ANCHOR: controller_snapshot
/// "Press a button" capture over every connected pad.
pub fn captured_button(ctx: &FrameContext<'_>) -> Option<(ControllerSlot, ControllerButton)> {
    ctx.input
        .controllers()
        .connected()
        .find_map(|(slot, pad)| pad.first_pressed().map(|button| (slot, button)))
}
// ANCHOR_END: controller_snapshot

// ANCHOR: controller_button
pub fn right_stick_aim(ctx: &FrameContext<'_>) -> Vec2 {
    let pad = ctx.input.controllers().slot(ControllerSlot::from_index(0));
    if !pad.button(ControllerButton::RightTrigger).is_down() {
        return Vec2::ZERO;
    }
    vec2(
        pad.axis(ControllerAxis::RightX),
        pad.axis(ControllerAxis::RightY),
    )
}
// ANCHOR_END: controller_button

// ANCHOR: input_event
/// Player 1's observed presses since the previous frame, oldest first.
/// A polled device can miss a tap between samples.
pub fn p1_presses(ctx: &FrameContext<'_>, history: &mut Vec<PlayerButton>) {
    for event in ctx.input.control_events() {
        if let ControlEventKind::Player {
            player: PlayerId::P1,
            button,
            down: true,
        } = event.kind
        {
            history.push(button);
        }
    }
}
// ANCHOR_END: input_event

// ANCHOR: device_event
/// The first key pressed since the previous frame, bound or not, for a
/// "press a key for Jump" controls screen.
pub fn first_key_pressed(ctx: &FrameContext<'_>) -> Option<KeyboardKey> {
    ctx.input
        .device_events()
        .iter()
        .find_map(|event| match event.kind {
            DeviceEventKind::Key { key, down: true } => Some(key),
            _ => None,
        })
}
// ANCHOR_END: device_event

// ANCHOR: input_bindings
/// Bind the key the player just pressed to P1's A button, keeping the rest.
pub fn rebind_p1_a(ctx: &mut FrameContext<'_>, key: KeyboardKey) -> anyhow::Result<()> {
    let mut bindings: Vec<KeyboardBinding> = ctx
        .input_bindings
        .keyboard()
        .iter()
        .copied()
        .filter(|binding| {
            binding.control
                != PortableControl::Player {
                    player: PlayerId::P1,
                    button: PlayerButton::A,
                }
        })
        .collect();
    bindings.push(KeyboardBinding::player(key, PlayerId::P1, PlayerButton::A));
    ctx.input_bindings.set_keyboard(&bindings)
}

/// Let the second pad drive player 1 as well.
pub fn share_p1(ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    ctx.input_bindings
        .set_controller_player(ControllerSlot::from_index(1), Some(PlayerId::P1))
}
// ANCHOR_END: input_bindings

// ANCHOR: input_capabilities
/// Show the controls screen only where the game, not the host, owns remapping.
pub fn offers_controls_screen(ctx: &FrameContext<'_>) -> bool {
    !ctx.input.capabilities().host_remaps_controls()
}

/// Prompt for keys only where a keyboard can exist.
pub fn controls_prompt(ctx: &FrameContext<'_>) -> &'static str {
    if ctx.input.capabilities().has_keyboard() {
        "Press a key or button"
    } else {
        "Press a button"
    }
}
// ANCHOR_END: input_capabilities

// ANCHOR: rumble
/// Shakes every pad that drives `player` when it takes a hit: a short, heavy
/// jolt on the strong motor with a lighter buzz on the weak one.
pub fn rumble_on_hit(ctx: &mut FrameContext<'_>, player: PlayerId) {
    let hit = RumbleEffect::dual(0.8, 0.3, std::time::Duration::from_millis(250));
    for (slot, pad) in ctx.input.controllers().connected() {
        if pad.has_rumble() && ctx.input_bindings.controller_player(slot) == Some(player) {
            ctx.rumble.play(slot, hit);
        }
    }
}

/// Stops every pad, for example when the game pauses.
pub fn stop_rumble(ctx: &mut FrameContext<'_>) {
    ctx.rumble.stop_all();
}
// ANCHOR_END: rumble

// ANCHOR: host_effect_fullscreen
/// Toggles fullscreen from the menu button and logs the change.
pub fn toggle_fullscreen(ctx: &mut FrameContext<'_>, fullscreen: &mut bool) {
    if ctx.input.system().menu().pressed() {
        *fullscreen = !*fullscreen;
        engine::log::info!("fullscreen: {fullscreen}");
        ctx.host_effects
            .push(engine::HostEffect::SetFullscreen(*fullscreen));
        ctx.host_effects
            .push(engine::HostEffect::SetCursorVisible(!*fullscreen));
    }
}
// ANCHOR_END: host_effect_fullscreen

// ANCHOR: host_effect_keep_screen_on
/// Keeps the screen on during play and cutscenes, and lets it sleep in menus.
pub fn keep_screen_on_during_play(ctx: &mut FrameContext<'_>, in_menu: bool) {
    ctx.host_effects
        .push(engine::HostEffect::SetKeepScreenOn(!in_menu));
}
// ANCHOR_END: host_effect_keep_screen_on

// ANCHOR: frame_time
const TICK: std::time::Duration = std::time::Duration::from_micros(16_667);

/// Count the steps due for a game running at about 60 ticks per second.
pub fn run_ticks(ctx: &FrameContext<'_>, accumulator: &mut std::time::Duration) -> u32 {
    if !ctx.focused {
        return 0; // pause while the window is in the background
    }
    match ctx.time.pacing() {
        FramePacing::Fixed { .. } => 1,
        FramePacing::Variable => {
            *accumulator += ctx.dt;
            let mut ticks = 0;
            while *accumulator >= TICK {
                *accumulator -= TICK;
                ticks += 1;
            }
            ticks
        }
    }
}

/// A possible seed for a game. Two starts can give the same value.
pub fn random_seed(ctx: &FrameContext<'_>) -> u64 {
    ctx.time.unix_time().as_nanos() as u64 ^ ctx.time.elapsed().as_nanos() as u64
}
// ANCHOR_END: frame_time

// ANCHOR: player_button
pub fn player_button(ctx: &FrameContext<'_>, button: PlayerButton) -> bool {
    ctx.input.players().p1().button(button).pressed()
}
// ANCHOR_END: player_button

// ANCHOR: pointer_button
pub fn pointer_button() -> ActionBinding {
    ActionBinding::pointer("select", PointerButton::Primary)
}
// ANCHOR_END: pointer_button

// ANCHOR: system_button
pub fn system_button() -> KeyboardBinding {
    KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back)
}
// ANCHOR_END: system_button

// ANCHOR: portable_control
pub fn portable_control() -> ActionBinding {
    ActionBinding::new(
        "jump",
        PortableControl::Player {
            player: PlayerId::P1,
            button: PlayerButton::A,
        },
    )
}
// ANCHOR_END: portable_control

// ANCHOR: input_limits
pub fn input_limits() -> (usize, usize, usize, usize) {
    (
        MAX_PLAYERS,
        MAX_ACTIONS,
        MAX_KEYBOARD_BINDINGS,
        MAX_ACTION_BINDINGS,
    )
}
// ANCHOR_END: input_limits

// ANCHOR: drag-character
pub struct Drag {
    pub position: Vec2,
    grab: Option<Vec2>,
}

impl Drag {
    pub fn new() -> Self {
        Self {
            position: vec2(96.0, 168.0),
            grab: None,
        }
    }

    pub fn update(&mut self, point: Option<Vec2>, button: engine::ButtonState) {
        let Some(point) = point.filter(|_| button.is_down()) else {
            self.grab = None;
            return;
        };
        if button.pressed() {
            let offset = point - self.position;
            let hit = (-64.0..64.0).contains(&offset.x) && (0.0..128.0).contains(&offset.y);
            self.grab = hit.then_some(offset);
        }
        if let Some(offset) = self.grab {
            self.position = point - offset;
        }
    }
}
// ANCHOR_END: drag-character

// ANCHOR: drag-frame
pub fn move_character(
    ctx: &mut FrameContext<'_>,
    character: ItemId,
    drag: &mut Drag,
) -> anyhow::Result<()> {
    let pointer = ctx.input.pointer();
    drag.update(pointer.position(), pointer.primary());
    ctx.renderer
        .update_sprite(character, SpriteMutation::new().position(drag.position))
}
// ANCHOR_END: drag-frame

#[test]
fn drag_keeps_offset_and_requires_a_fresh_hit_after_leaving() {
    use engine::ButtonState;
    let mut drag = Drag::new();
    let press = ButtonState::from_down_transition(false, true);
    let hold = ButtonState::from_down_transition(true, true);
    drag.update(Some(vec2(160.0, 200.0)), press);
    drag.update(Some(vec2(100.0, 200.0)), hold);
    assert_eq!(drag.position, vec2(96.0, 168.0));
    drag.update(None, ButtonState::default());
    drag.update(Some(vec2(32.0, 168.0)), press);
    drag.update(Some(vec2(232.0, 208.0)), hold);
    assert_eq!(drag.position, vec2(296.0, 208.0));
    drag.update(None, hold);
    drag.update(Some(vec2(300.0, 220.0)), hold);
    assert_eq!(drag.position, vec2(296.0, 208.0));
}

#[test]
fn command_slides_across_frames_and_discards_incomplete_history() {
    use PlayerButton::{Left, A};
    let press = |sequence, ms, button| ControlEvent {
        sequence,
        time: std::time::Duration::from_millis(ms),
        kind: ControlEventKind::Player {
            player: PlayerId::P1,
            button,
            down: true,
        },
    };
    let first = [press(1, 0, A), press(2, 100, Left), press(3, 250, A)];
    let last = [press(4, 600, Left)];
    let mut recent = Vec::new();
    assert!(!match_presses(&first, false, &mut recent));
    assert!(match_presses(&last, false, &mut recent));
    assert!(recent.is_empty());
    assert!(!match_presses(&first, false, &mut recent));
    assert!(!match_presses(&last, true, &mut recent));
    assert!(recent.is_empty());
    assert!(!match_presses(&first, false, &mut recent));
    assert!(!match_presses(&[press(4, 601, Left)], false, &mut recent));
}

// ANCHOR: bounded_pickups
use std::collections::VecDeque;

pub fn play_pickup(
    audio: &mut engine::Audio,
    sound: Sound,
    voices: &mut VecDeque<PlaybackHandle>,
) -> anyhow::Result<()> {
    voices.retain(|&voice| audio.playback_status(voice).is_alive());
    if !audio.is_unlocked() || audio.sound_status(sound)? != ResourceStatus::Ready {
        return Ok(());
    }
    if voices.len() == 3 {
        if let Some(oldest) = voices.pop_front() {
            audio.stop(oldest);
        }
    }
    voices.push_back(audio.play(sound, PlayParams::default().volume(0.25))?);
    Ok(())
}
// ANCHOR_END: bounded_pickups

#[test]
fn fourth_pickup_replaces_the_oldest_live_voice() -> anyhow::Result<()> {
    let mut audio = engine::host::RuntimeBuilder::new()?.take_audio(AudioConfig::default())?;
    let sound = audio.create_sound(SoundPayload::Pcm(decoded_pcm()?))?;
    let mut voices = VecDeque::new();
    for _ in 0..3 {
        play_pickup(&mut audio, sound, &mut voices)?;
    }
    let first = voices[0];
    let second = voices[1];
    audio.pause(first)?;
    play_pickup(&mut audio, sound, &mut voices)?;
    assert_eq!(audio.playback_status(first), PlaybackStatus::Stopped);
    assert_eq!(voices.len(), 3);
    assert_eq!(voices[0], second);
    audio.stop(voices[1]);
    play_pickup(&mut audio, sound, &mut voices)?;
    assert_eq!(voices.len(), 3);
    assert_eq!(voices[0], second);
    Ok(())
}

// ANCHOR: stereo_frames
pub fn send_stereo(
    audio: &mut engine::Audio,
    stream: Sound,
    pending: &[i16],
) -> anyhow::Result<usize> {
    let accepted_frames = audio.push_pcm(stream, pending)?;
    Ok(accepted_frames * 2)
}
// ANCHOR_END: stereo_frames

#[test]
fn stereo_counts_pairs_and_rejects_half_a_frame() -> anyhow::Result<()> {
    let mut audio = engine::host::RuntimeBuilder::new()?.take_audio(AudioConfig::default())?;
    let stream = audio.create_pcm_stream(PcmStreamConfig::new(8_000, 2).buffer_frames(4))?;
    assert_eq!(audio.pcm_stream_free_frames(stream)?, 4);
    assert_eq!(send_stereo(&mut audio, stream, &[1, 2, 3, 4])?, 4);
    assert!(send_stereo(&mut audio, stream, &[1, 2, 3]).is_err());
    Ok(())
}
