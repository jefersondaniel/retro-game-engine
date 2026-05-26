use std::collections::HashMap;
use std::fmt;
use std::io::{Read, Seek};
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

pub mod host;

pub type Result<T> = anyhow::Result<T>;

static NEXT_IMAGE_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_SOUND_ID: AtomicU64 = AtomicU64::new(1);

pub trait Game: Sized + 'static {
    fn config() -> GameConfig {
        GameConfig::default()
    }

    fn loaders() -> Vec<BoxedLoader> {
        Vec::new()
    }

    fn new(ctx: &mut FrameContext<'_>) -> Result<Self>;

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> Result<()>;

    fn on_graphics_reset(&mut self, _ctx: &mut FrameContext<'_>) -> Result<()> {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameConfig {
    pub title: &'static str,
    pub internal_resolution: (u32, u32),
    pub audio: AudioConfig,
    pub input: InputConfig,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            title: "retro-game-engine",
            internal_resolution: (640, 480),
            audio: AudioConfig::default(),
            input: InputConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioConfig {
    pub sample_rate: u32,
    pub channels: u16,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            channels: 2,
        }
    }
}

#[derive(Debug)]
pub struct FrameContext<'a> {
    pub frame: u64,
    pub dt: Duration,
    pub input: &'a SampledInputs,
    pub assets: &'a mut Assets,
    pub renderer: &'a mut Renderer,
    pub audio: &'a mut Audio,
    pub host_effects: &'a mut Vec<HostEffect>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SampledInputs {
    system: SystemInputSnapshot,
    players: PlayerInputSet,
    pointer: PointerInputSnapshot,
    text: TextInputSnapshot,
    actions: ActionInputSnapshot,
}

impl SampledInputs {
    pub fn from_snapshots(
        system: SystemInputSnapshot,
        players: PlayerInputSet,
        pointer: PointerInputSnapshot,
        text: TextInputSnapshot,
    ) -> Self {
        Self {
            system,
            players,
            pointer,
            text,
            actions: ActionInputSnapshot::default(),
        }
    }

    pub fn system(&self) -> &SystemInputSnapshot {
        &self.system
    }

    pub fn players(&self) -> &PlayerInputSet {
        &self.players
    }

    pub fn pointer(&self) -> &PointerInputSnapshot {
        &self.pointer
    }

    pub fn text(&self) -> &TextInputSnapshot {
        &self.text
    }

    pub fn action(&self, name: &str) -> ButtonState {
        self.actions.action(name)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ButtonState {
    is_down: bool,
    pressed: bool,
    released: bool,
}

impl ButtonState {
    pub const fn new(is_down: bool, pressed: bool, released: bool) -> Self {
        Self {
            is_down,
            pressed,
            released,
        }
    }

    pub const fn from_down_transition(previous_down: bool, current_down: bool) -> Self {
        Self {
            is_down: current_down,
            pressed: !previous_down && current_down,
            released: previous_down && !current_down,
        }
    }

    pub fn is_down(self) -> bool {
        self.is_down
    }

    pub fn pressed(self) -> bool {
        self.pressed
    }

    pub fn released(self) -> bool {
        self.released
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SystemInputSnapshot {
    start: ButtonState,
    back: ButtonState,
    menu: ButtonState,
}

impl SystemInputSnapshot {
    pub const fn new(start: ButtonState, back: ButtonState, menu: ButtonState) -> Self {
        Self { start, back, menu }
    }

    pub fn button(&self, button: SystemButton) -> ButtonState {
        match button {
            SystemButton::Start => self.start,
            SystemButton::Back => self.back,
            SystemButton::Menu => self.menu,
        }
    }

    pub fn start(&self) -> ButtonState {
        self.start
    }

    pub fn back(&self) -> ButtonState {
        self.back
    }

    pub fn menu(&self) -> ButtonState {
        self.menu
    }

    pub fn start_pressed(&self) -> bool {
        self.start.pressed()
    }

    pub fn set_start_pressed(&mut self, pressed: bool) {
        self.start = ButtonState::new(pressed, pressed, false);
    }
}

pub const PLAYER_SLOTS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerInputSet {
    players: [PlayerInputSnapshot; PLAYER_SLOTS],
}

impl Default for PlayerInputSet {
    fn default() -> Self {
        Self {
            players: [PlayerInputSnapshot::default(); PLAYER_SLOTS],
        }
    }
}

impl PlayerInputSet {
    pub fn new(players: [PlayerInputSnapshot; PLAYER_SLOTS]) -> Self {
        Self { players }
    }

    pub fn player(&self, index: usize) -> Option<&PlayerInputSnapshot> {
        self.players.get(index)
    }

    pub fn player0(&self) -> &PlayerInputSnapshot {
        &self.players[0]
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PlayerInputSnapshot {
    up: ButtonState,
    down: ButtonState,
    left: ButtonState,
    right: ButtonState,
    action_south: ButtonState,
    action_east: ButtonState,
    action_west: ButtonState,
    action_north: ButtonState,
}

impl PlayerInputSnapshot {
    pub const fn new() -> Self {
        Self {
            up: ButtonState::new(false, false, false),
            down: ButtonState::new(false, false, false),
            left: ButtonState::new(false, false, false),
            right: ButtonState::new(false, false, false),
            action_south: ButtonState::new(false, false, false),
            action_east: ButtonState::new(false, false, false),
            action_west: ButtonState::new(false, false, false),
            action_north: ButtonState::new(false, false, false),
        }
    }

    pub fn with_button(mut self, button: PlayerButton, state: ButtonState) -> Self {
        self.set_button(button, state);
        self
    }

    pub fn set_button(&mut self, button: PlayerButton, state: ButtonState) {
        match button {
            PlayerButton::Up => self.up = state,
            PlayerButton::Down => self.down = state,
            PlayerButton::Left => self.left = state,
            PlayerButton::Right => self.right = state,
            PlayerButton::ActionSouth => self.action_south = state,
            PlayerButton::ActionEast => self.action_east = state,
            PlayerButton::ActionWest => self.action_west = state,
            PlayerButton::ActionNorth => self.action_north = state,
        }
    }

    pub fn button(&self, button: PlayerButton) -> ButtonState {
        match button {
            PlayerButton::Up => self.up,
            PlayerButton::Down => self.down,
            PlayerButton::Left => self.left,
            PlayerButton::Right => self.right,
            PlayerButton::ActionSouth => self.action_south,
            PlayerButton::ActionEast => self.action_east,
            PlayerButton::ActionWest => self.action_west,
            PlayerButton::ActionNorth => self.action_north,
        }
    }

    pub fn up(&self) -> ButtonState {
        self.up
    }

    pub fn down(&self) -> ButtonState {
        self.down
    }

    pub fn left(&self) -> ButtonState {
        self.left
    }

    pub fn right(&self) -> ButtonState {
        self.right
    }

    pub fn action_south(&self) -> ButtonState {
        self.action_south
    }

    pub fn action_east(&self) -> ButtonState {
        self.action_east
    }

    pub fn action_west(&self) -> ButtonState {
        self.action_west
    }

    pub fn action_north(&self) -> ButtonState {
        self.action_north
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemButton {
    Start,
    Back,
    Menu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayerButton {
    Up,
    Down,
    Left,
    Right,
    ActionSouth,
    ActionEast,
    ActionWest,
    ActionNorth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerButton {
    Primary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PortableControl {
    System(SystemButton),
    Player { player: usize, button: PlayerButton },
    Pointer(PointerButton),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputBinding {
    pub action: &'static str,
    pub control: PortableControl,
}

impl InputBinding {
    pub const fn new(action: &'static str, control: PortableControl) -> Self {
        Self { action, control }
    }

    pub const fn system(action: &'static str, button: SystemButton) -> Self {
        Self::new(action, PortableControl::System(button))
    }

    pub const fn player(action: &'static str, player: usize, button: PlayerButton) -> Self {
        Self::new(action, PortableControl::Player { player, button })
    }

    pub const fn pointer(action: &'static str, button: PointerButton) -> Self {
        Self::new(action, PortableControl::Pointer(button))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputConfig {
    pub bindings: &'static [InputBinding],
}

impl InputConfig {
    pub const fn new(bindings: &'static [InputBinding]) -> Self {
        Self { bindings }
    }
}

impl Default for InputConfig {
    fn default() -> Self {
        Self { bindings: &[] }
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct PointerInputSnapshot {
    is_inside: bool,
    position: Option<(f32, f32)>,
    delta: (f32, f32),
    primary: ButtonState,
}

impl PointerInputSnapshot {
    pub fn new(
        is_inside: bool,
        position: Option<(f32, f32)>,
        delta: (f32, f32),
        primary: ButtonState,
    ) -> Self {
        Self {
            is_inside,
            position: position.filter(|_| is_inside),
            delta: if is_inside { delta } else { (0.0, 0.0) },
            primary,
        }
    }

    pub fn is_inside(&self) -> bool {
        self.is_inside
    }

    pub fn position(&self) -> Option<(f32, f32)> {
        self.position
    }

    pub fn delta(&self) -> (f32, f32) {
        self.delta
    }

    pub fn primary(&self) -> ButtonState {
        self.primary
    }

    pub fn button(&self, button: PointerButton) -> ButtonState {
        match button {
            PointerButton::Primary => self.primary,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct TextInputSnapshot;

impl TextInputSnapshot {
    pub fn is_empty(&self) -> bool {
        true
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ActionInputSnapshot {
    states: HashMap<&'static str, ButtonState>,
}

impl ActionInputSnapshot {
    pub fn action(&self, name: &str) -> ButtonState {
        self.states.get(name).copied().unwrap_or_default()
    }
}

#[derive(Debug, Clone)]
pub struct InputResolver {
    bindings: &'static [InputBinding],
    previous_action_down: HashMap<&'static str, bool>,
}

impl InputResolver {
    pub fn new(config: InputConfig) -> Self {
        Self {
            bindings: config.bindings,
            previous_action_down: HashMap::new(),
        }
    }

    pub fn resolve(&mut self, mut inputs: SampledInputs) -> SampledInputs {
        let mut current_action_down = HashMap::new();
        for binding in self.bindings {
            let is_down = control_state(&inputs, binding.control).is_down();
            current_action_down
                .entry(binding.action)
                .and_modify(|current| *current |= is_down)
                .or_insert(is_down);
        }

        let states = current_action_down
            .iter()
            .map(|(&action, &is_down)| {
                let previous_down = self
                    .previous_action_down
                    .get(action)
                    .copied()
                    .unwrap_or(false);
                (
                    action,
                    ButtonState::from_down_transition(previous_down, is_down),
                )
            })
            .collect();
        self.previous_action_down = current_action_down;
        inputs.actions = ActionInputSnapshot { states };
        inputs
    }
}

fn control_state(inputs: &SampledInputs, control: PortableControl) -> ButtonState {
    match control {
        PortableControl::System(button) => inputs.system.button(button),
        PortableControl::Player { player, button } => inputs
            .players
            .player(player)
            .map(|snapshot| snapshot.button(button))
            .unwrap_or_default(),
        PortableControl::Pointer(button) => inputs.pointer.button(button),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostEffect {
    RequestQuit,
    RequestOutputSize { width: u32, height: u32 },
    SetWindowTitle(String),
    ReportError(String),
    RequestGraphicsReset,
}

pub trait ReadSeek: Read + Seek {}
impl<T: Read + Seek> ReadSeek for T {}

pub type StreamPayload = Box<dyn ReadSeek + Send + 'static>;

pub trait Loader: Send + Sync + 'static {
    type Output: Send + 'static;

    fn extensions(&self) -> &'static [&'static str];
    fn load(&self, stream: StreamPayload, deps: &LoadDeps) -> Result<Self::Output>;
}

#[derive(Debug, Default)]
pub struct LoadDeps;

#[derive(Debug, Clone)]
pub struct BoxedLoader;

impl BoxedLoader {
    pub fn new<L: Loader>(_loader: L) -> Self {
        Self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetKind {
    Image,
    Sound,
}

#[derive(Debug, Clone)]
pub struct LoadRequest {
    pub id: u64,
    pub path: String,
    pub kind: AssetKind,
}

#[derive(Debug)]
pub struct CompletedLoad {
    pub id: u64,
    pub result: std::result::Result<LoadedAsset, String>,
}

impl CompletedLoad {
    pub fn failed(request: &LoadRequest, error: impl Into<String>) -> Self {
        Self {
            id: request.id,
            result: Err(error.into()),
        }
    }
}

#[derive(Debug)]
pub enum LoadedAsset {
    Image(ImageData),
    Sound(SoundData),
}

pub type LoadRequestRx = Receiver<LoadRequest>;
pub type CompletedLoadTx = Sender<CompletedLoad>;

pub struct LoadChannels {
    pub requests: LoadRequestRx,
    pub completions: CompletedLoadTx,
}

#[derive(Debug)]
pub struct Assets {
    request_tx: Sender<LoadRequest>,
    request_rx: Option<LoadRequestRx>,
    completion_tx: CompletedLoadTx,
    completion_rx: Receiver<CompletedLoad>,
    images_by_path: HashMap<String, Image>,
    images_by_request: HashMap<u64, Image>,
    sounds_by_path: HashMap<String, Sound>,
    sounds_by_request: HashMap<u64, Sound>,
    next_request_id: u64,
}

impl Assets {
    pub fn new() -> Self {
        let (request_tx, request_rx) = mpsc::channel();
        let (completion_tx, completion_rx) = mpsc::channel();
        Self {
            request_tx,
            request_rx: Some(request_rx),
            completion_tx,
            completion_rx,
            images_by_path: HashMap::new(),
            images_by_request: HashMap::new(),
            sounds_by_path: HashMap::new(),
            sounds_by_request: HashMap::new(),
            next_request_id: 1,
        }
    }

    pub fn register_boxed(&mut self, _loader: BoxedLoader) {}

    pub fn load_channels(&mut self) -> Option<LoadChannels> {
        self.request_rx.take().map(|requests| LoadChannels {
            requests,
            completions: self.completion_tx.clone(),
        })
    }

    pub fn load_image(&mut self, path: &str) -> Image {
        if let Some(image) = self.images_by_path.get(path) {
            return image.clone();
        }

        let id = self.next_request_id;
        self.next_request_id += 1;

        let image = Image::loading();
        self.images_by_path.insert(path.to_string(), image.clone());
        self.images_by_request.insert(id, image.clone());

        let request = LoadRequest {
            id,
            path: path.to_string(),
            kind: AssetKind::Image,
        };
        if let Err(error) = self.request_tx.send(request) {
            image.set_failed(format!("failed to enqueue image load: {error}"));
        }

        image
    }

    pub fn load_audio(&mut self, path: &str) -> Sound {
        if let Some(sound) = self.sounds_by_path.get(path) {
            return sound.clone();
        }

        let id = self.next_request_id;
        self.next_request_id += 1;

        let sound = Sound::loading();
        self.sounds_by_path.insert(path.to_string(), sound.clone());
        self.sounds_by_request.insert(id, sound.clone());

        let request = LoadRequest {
            id,
            path: path.to_string(),
            kind: AssetKind::Sound,
        };
        if let Err(error) = self.request_tx.send(request) {
            sound.set_failed(format!("failed to enqueue audio load: {error}"));
        }

        sound
    }

    pub fn prepare(&mut self) -> Result<()> {
        loop {
            match self.completion_rx.try_recv() {
                Ok(completed) => self.apply_completion(completed),
                Err(TryRecvError::Empty) => return Ok(()),
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
    }

    fn apply_completion(&mut self, completed: CompletedLoad) {
        match completed.result {
            Ok(LoadedAsset::Image(data)) => {
                if let Some(image) = self.images_by_request.get(&completed.id) {
                    image.set_installing(data);
                }
            }
            Ok(LoadedAsset::Sound(data)) => {
                if let Some(sound) = self.sounds_by_request.get(&completed.id) {
                    sound.set_installing(data);
                }
            }
            Err(error) => {
                if let Some(image) = self.images_by_request.get(&completed.id) {
                    image.set_failed(error.clone());
                }
                if let Some(sound) = self.sounds_by_request.get(&completed.id) {
                    sound.set_failed(error);
                }
            }
        }
    }

    #[doc(hidden)]
    pub fn prepare_audio(&mut self, audio: &mut Audio) -> Result<()> {
        for sound in self.sounds_by_request.values() {
            if let Some(data) = sound.take_installing() {
                if let Err(error) = audio.install_sound(sound, data) {
                    sound.set_failed(error.to_string());
                }
            }
        }
        Ok(())
    }
}

impl Default for Assets {
    fn default() -> Self {
        Self::new()
    }
}

pub fn decode_load_request(request: &LoadRequest, bytes: Vec<u8>) -> CompletedLoad {
    match request.kind {
        AssetKind::Image => match decode_image_data(&request.path, &bytes) {
            Ok(data) => CompletedLoad {
                id: request.id,
                result: Ok(LoadedAsset::Image(data)),
            },
            Err(error) => CompletedLoad::failed(request, error.to_string()),
        },
        AssetKind::Sound => match decode_sound_data(&request.path, bytes) {
            Ok(data) => CompletedLoad {
                id: request.id,
                result: Ok(LoadedAsset::Sound(data)),
            },
            Err(error) => CompletedLoad::failed(request, error.to_string()),
        },
    }
}

pub fn decode_image_data(path: &str, bytes: &[u8]) -> Result<ImageData> {
    let extension = path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if extension != "png" {
        anyhow::bail!("unsupported image format for {path:?}; only PNG is implemented")
    }

    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|error| anyhow::anyhow!("failed to decode PNG {path:?}: {error}"))?
        .to_rgba8();
    let (width, height) = image.dimensions();
    ImageData::rgba8(width, height, image.into_raw())
}

pub fn decode_sound_data(path: &str, bytes: Vec<u8>) -> Result<SoundData> {
    let extension = path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "ogg" => SoundData::encoded(bytes, "audio/ogg"),
        _ => anyhow::bail!("unsupported audio format for {path:?}; only OGG is implemented"),
    }
}

#[derive(Clone)]
pub struct Image {
    id: u64,
    state: Arc<Mutex<AssetState<ImageData>>>,
}

impl Image {
    fn loading() -> Self {
        Self {
            id: NEXT_IMAGE_ID.fetch_add(1, Ordering::Relaxed),
            state: Arc::new(Mutex::new(AssetState::Loading)),
        }
    }

    fn ready(data: ImageData) -> Self {
        Self {
            id: NEXT_IMAGE_ID.fetch_add(1, Ordering::Relaxed),
            state: Arc::new(Mutex::new(AssetState::Ready(data))),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn is_ready(&self) -> bool {
        matches!(
            *self.state.lock().expect("image state lock poisoned"),
            AssetState::Ready(_)
        )
    }

    pub fn dimensions(&self) -> Option<(u32, u32)> {
        match &*self.state.lock().expect("image state lock poisoned") {
            AssetState::Installing(data) | AssetState::Ready(data) => Some(data.dimensions()),
            AssetState::Loading | AssetState::Failed(_) => None,
        }
    }

    pub fn ready_data(&self) -> Option<ImageData> {
        match &*self.state.lock().expect("image state lock poisoned") {
            AssetState::Ready(data) => Some(data.clone()),
            AssetState::Loading | AssetState::Installing(_) | AssetState::Failed(_) => None,
        }
    }

    pub fn error(&self) -> Option<String> {
        match &*self.state.lock().expect("image state lock poisoned") {
            AssetState::Failed(error) => Some(error.clone()),
            AssetState::Loading | AssetState::Installing(_) | AssetState::Ready(_) => None,
        }
    }

    fn set_installing(&self, data: ImageData) {
        *self.state.lock().expect("image state lock poisoned") = AssetState::Installing(data);
    }

    fn finish_installing(&self) {
        let mut state = self.state.lock().expect("image state lock poisoned");
        let AssetState::Installing(data) = &*state else {
            return;
        };
        *state = AssetState::Ready(data.clone());
    }

    fn set_failed(&self, error: String) {
        *self.state.lock().expect("image state lock poisoned") = AssetState::Failed(error);
    }
}

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Image")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AssetState<T> {
    Loading,
    Installing(T),
    Ready(T),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageData {
    Rgba8 {
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    },
}

impl ImageData {
    pub fn rgba8(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self> {
        let expected_len = width as usize * height as usize * 4;
        if pixels.len() != expected_len {
            anyhow::bail!(
                "RGBA8 image buffer has {} bytes, expected {expected_len} for {width}x{height}",
                pixels.len()
            );
        }
        Ok(Self::Rgba8 {
            width,
            height,
            pixels,
        })
    }

    pub fn dimensions(&self) -> (u32, u32) {
        match self {
            Self::Rgba8 { width, height, .. } => (*width, *height),
        }
    }

    pub fn pixels(&self) -> &[u8] {
        match self {
            Self::Rgba8 { pixels, .. } => pixels,
        }
    }
}

#[derive(Clone)]
pub struct Sound {
    id: u64,
    state: Arc<Mutex<SoundState>>,
}

impl Sound {
    fn loading() -> Self {
        Self {
            id: NEXT_SOUND_ID.fetch_add(1, Ordering::Relaxed),
            state: Arc::new(Mutex::new(SoundState::Loading)),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn is_ready(&self) -> bool {
        matches!(
            *self.state.lock().expect("sound state lock poisoned"),
            SoundState::Ready(_)
        )
    }

    pub fn is_loading(&self) -> bool {
        matches!(
            *self.state.lock().expect("sound state lock poisoned"),
            SoundState::Loading | SoundState::Installing(_)
        )
    }

    pub fn error(&self) -> Option<String> {
        match &*self.state.lock().expect("sound state lock poisoned") {
            SoundState::Failed(error) => Some(error.clone()),
            SoundState::Loading | SoundState::Installing(_) | SoundState::Ready(_) => None,
        }
    }

    fn backend_id(&self) -> Option<BackendSoundId> {
        match &*self.state.lock().expect("sound state lock poisoned") {
            SoundState::Ready(installed) => Some(installed.backend_id),
            SoundState::Loading | SoundState::Installing(_) | SoundState::Failed(_) => None,
        }
    }

    fn set_installing(&self, data: SoundData) {
        *self.state.lock().expect("sound state lock poisoned") = SoundState::Installing(data);
    }

    fn take_installing(&self) -> Option<SoundData> {
        let mut state = self.state.lock().expect("sound state lock poisoned");
        let SoundState::Installing(data) = &*state else {
            return None;
        };
        let data = data.clone();
        *state = SoundState::Loading;
        Some(data)
    }

    fn set_ready(&self, data: SoundData, backend_id: BackendSoundId) {
        *self.state.lock().expect("sound state lock poisoned") =
            SoundState::Ready(InstalledSound { data, backend_id });
    }

    fn set_failed(&self, error: String) {
        *self.state.lock().expect("sound state lock poisoned") = SoundState::Failed(error);
    }
}

impl fmt::Debug for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sound")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SoundState {
    Loading,
    Installing(SoundData),
    Ready(InstalledSound),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct InstalledSound {
    data: SoundData,
    backend_id: BackendSoundId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundData {
    pub payload: SoundPayload,
}

impl SoundData {
    pub fn encoded(bytes: Vec<u8>, mime: &'static str) -> Result<Self> {
        if bytes.is_empty() {
            anyhow::bail!("encoded sound payload is empty");
        }
        Ok(Self {
            payload: SoundPayload::Encoded { bytes, mime },
        })
    }

    pub fn pcm(pcm: DecodedPcm) -> Self {
        Self {
            payload: SoundPayload::Pcm(pcm),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundPayload {
    Pcm(DecodedPcm),
    Encoded { bytes: Vec<u8>, mime: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedPcm {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<i16>,
}

impl DecodedPcm {
    pub fn new(sample_rate: u32, channels: u16, samples: Vec<i16>) -> Result<Self> {
        if sample_rate == 0 {
            anyhow::bail!("PCM sample rate must be non-zero");
        }
        if channels == 0 {
            anyhow::bail!("PCM channel count must be non-zero");
        }
        if samples.len() % channels as usize != 0 {
            anyhow::bail!(
                "PCM sample count {} is not divisible by channel count {channels}",
                samples.len()
            );
        }
        Ok(Self {
            sample_rate,
            channels,
            samples,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlaybackHandle(u64);

impl PlaybackHandle {
    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioGroupId(u64);

impl AudioGroupId {
    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayParams {
    pub volume: f32,
    pub pan: f32,
    pub pitch: f32,
    pub looping: bool,
    pub group: Option<AudioGroupId>,
}

impl Default for PlayParams {
    fn default() -> Self {
        Self {
            volume: 1.0,
            pan: 0.0,
            pitch: 1.0,
            looping: false,
            group: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BackendSoundId(u64);

impl BackendSoundId {
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BackendPlaybackId(u64);

impl BackendPlaybackId {
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    pub fn raw(self) -> u64 {
        self.0
    }
}

pub enum BackendInstall {
    Ready(BackendSoundId),
    Pending,
}

pub enum BackendPlay {
    Started(BackendPlaybackId),
    Suppressed,
}

#[derive(Clone)]
pub struct Atlas {
    image: Image,
}

impl Atlas {
    pub fn image(&self) -> &Image {
        &self.image
    }
}

impl fmt::Debug for Atlas {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Atlas").field("image", &self.image).finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtlasRegionRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl AtlasRegionRect {
    pub fn new(x: u32, y: u32, width: u32, height: u32) -> Result<Self> {
        if width == 0 || height == 0 {
            anyhow::bail!("atlas region width and height must be non-zero");
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }
}

#[derive(Clone)]
pub struct AtlasRegion {
    inner: Arc<AtlasRegionInner>,
}

impl AtlasRegion {
    fn new(atlas: Atlas, rect: AtlasRegionRect) -> Self {
        let state = if let Some(error) = atlas.image.error() {
            AtlasRegionState::Failed(format!("atlas source image failed: {error}"))
        } else if atlas.image.is_ready() {
            match validate_atlas_rect(rect, atlas.image.dimensions()) {
                Ok(()) => AtlasRegionState::Ready,
                Err(error) => AtlasRegionState::Failed(error.to_string()),
            }
        } else {
            AtlasRegionState::Pending
        };

        Self {
            inner: Arc::new(AtlasRegionInner {
                atlas,
                rect,
                state: Mutex::new(state),
            }),
        }
    }

    pub fn is_ready(&self) -> bool {
        matches!(
            *self.inner.state.lock().expect("atlas region lock poisoned"),
            AtlasRegionState::Ready
        )
    }

    pub fn is_failed(&self) -> bool {
        matches!(
            *self.inner.state.lock().expect("atlas region lock poisoned"),
            AtlasRegionState::Failed(_)
        )
    }

    pub fn error(&self) -> Option<String> {
        match &*self.inner.state.lock().expect("atlas region lock poisoned") {
            AtlasRegionState::Failed(error) => Some(error.clone()),
            AtlasRegionState::Pending | AtlasRegionState::Ready => None,
        }
    }

    pub fn rect(&self) -> AtlasRegionRect {
        self.inner.rect
    }

    fn atlas(&self) -> &Atlas {
        &self.inner.atlas
    }

    fn source_image(&self) -> &Image {
        self.atlas().image()
    }

    fn validate_if_possible(&self) {
        let mut state = self.inner.state.lock().expect("atlas region lock poisoned");
        if !matches!(*state, AtlasRegionState::Pending) {
            return;
        }

        if let Some(error) = self.source_image().error() {
            *state = AtlasRegionState::Failed(format!("atlas source image failed: {error}"));
            return;
        }

        if self.source_image().is_ready() {
            *state = match validate_atlas_rect(self.rect(), self.source_image().dimensions()) {
                Ok(()) => AtlasRegionState::Ready,
                Err(error) => AtlasRegionState::Failed(error.to_string()),
            };
        }
    }
}

impl fmt::Debug for AtlasRegion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AtlasRegion")
            .field("rect", &self.rect())
            .field("is_ready", &self.is_ready())
            .field("is_failed", &self.is_failed())
            .finish()
    }
}

#[derive(Debug)]
struct AtlasRegionInner {
    atlas: Atlas,
    rect: AtlasRegionRect,
    state: Mutex<AtlasRegionState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AtlasRegionState {
    Pending,
    Ready,
    Failed(String),
}

fn validate_atlas_rect(rect: AtlasRegionRect, dimensions: Option<(u32, u32)>) -> Result<()> {
    let Some((image_width, image_height)) = dimensions else {
        anyhow::bail!("atlas source image dimensions are unavailable");
    };
    let right = rect
        .x
        .checked_add(rect.width)
        .ok_or_else(|| anyhow::anyhow!("atlas region x + width overflows"))?;
    let bottom = rect
        .y
        .checked_add(rect.height)
        .ok_or_else(|| anyhow::anyhow!("atlas region y + height overflows"))?;
    if right > image_width || bottom > image_height {
        anyhow::bail!(
            "atlas region ({}, {}, {}, {}) exceeds source image bounds {}x{}",
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            image_width,
            image_height
        );
    }
    Ok(())
}

pub trait AudioBackend: 'static {
    fn install_sound(&mut self, sound_id: u64, payload: &SoundPayload) -> Result<BackendInstall>;

    fn poll_installs(&mut self) -> Vec<(u64, std::result::Result<BackendSoundId, String>)> {
        Vec::new()
    }

    fn play(&mut self, sound: BackendSoundId, params: &PlayParams) -> Result<BackendPlay>;

    fn stop(&mut self, _playback: BackendPlaybackId) {}

    fn set_params(&mut self, _playback: BackendPlaybackId, _params: &PlayParams) -> Result<()> {
        Ok(())
    }

    fn fill(&mut self, buffer: &mut [i16]) {
        buffer.fill(0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayerId(u64);

impl LayerId {
    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemId(u64);

impl ItemId {
    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerConfig {
    pub priority: i32,
}

impl Default for LayerConfig {
    fn default() -> Self {
        Self { priority: 0 }
    }
}

#[derive(Debug, Clone)]
pub enum SpriteSource {
    Image(Image),
    AtlasRegion(AtlasRegion),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpriteInit {
    pub layer: LayerId,
    pub z: i32,
    pub position: (f32, f32),
    pub scale: f32,
    pub color_mod: Color,
}

impl SpriteInit {
    pub fn new(layer: LayerId) -> Self {
        Self {
            layer,
            z: 0,
            position: (0.0, 0.0),
            scale: 1.0,
            color_mod: Color::WHITE,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct SpriteMutation {
    source: Option<SpriteSource>,
    z: Option<i32>,
    position: Option<(f32, f32)>,
    scale: Option<f32>,
    color_mod: Option<Color>,
}

impl SpriteMutation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_source(&mut self, source: SpriteSource) {
        self.source = Some(source);
    }

    pub fn set_z(&mut self, z: i32) {
        self.z = Some(z);
    }

    pub fn set_position(&mut self, x: f32, y: f32) {
        self.position = Some((x, y));
    }

    pub fn set_scale(&mut self, scale: f32) {
        self.scale = Some(scale);
    }

    pub fn set_color_mod(&mut self, color: Color) {
        self.color_mod = Some(color);
    }
}

#[derive(Debug, Clone)]
pub struct RenderSprite {
    pub item: ItemId,
    pub image: Image,
    pub image_data: ImageData,
    pub source_rect: AtlasRegionRect,
    pub position: (f32, f32),
    pub size: (f32, f32),
    pub color_mod: Color,
}

#[derive(Debug, thiserror::Error)]
#[error("stale handle: {kind:?} #{id}")]
pub struct StaleHandle {
    pub kind: HandleKind,
    pub id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleKind {
    Layer,
    Item,
    AudioGroup,
}

#[derive(Debug)]
pub struct Renderer {
    clear_color: Color,
    next_layer_id: u64,
    next_item_id: u64,
    next_insertion_order: u64,
    layers: HashMap<LayerId, Layer>,
    sprites: HashMap<ItemId, Sprite>,
    atlas_regions: Vec<Weak<AtlasRegionInner>>,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl Renderer {
    pub fn new(config: RendererConfig) -> Result<Self> {
        Ok(Self {
            clear_color: config.clear_color,
            next_layer_id: 1,
            next_item_id: 1,
            next_insertion_order: 1,
            layers: HashMap::new(),
            sprites: HashMap::new(),
            atlas_regions: Vec::new(),
            _not_send_sync: PhantomData,
        })
    }

    pub fn clear_color(&self) -> Color {
        self.clear_color
    }

    pub fn set_clear_color(&mut self, color: Color) {
        self.clear_color = color;
    }

    pub fn create_image(&mut self, data: ImageData) -> Result<Image> {
        Ok(Image::ready(data))
    }

    pub fn create_atlas(&mut self, image: Image) -> Result<Atlas> {
        Ok(Atlas { image })
    }

    pub fn atlas_region(&mut self, atlas: &Atlas, rect: AtlasRegionRect) -> Result<AtlasRegion> {
        if rect.width == 0 || rect.height == 0 {
            anyhow::bail!("atlas region width and height must be non-zero");
        }
        if atlas.image().is_ready() {
            validate_atlas_rect(rect, atlas.image().dimensions())?;
        }

        let region = AtlasRegion::new(atlas.clone(), rect);
        self.atlas_regions.push(Arc::downgrade(&region.inner));
        Ok(region)
    }

    pub fn create_layer(&mut self, config: LayerConfig) -> Result<LayerId> {
        let id = LayerId(self.next_layer_id);
        self.next_layer_id += 1;
        self.layers.insert(id, Layer { config });
        Ok(id)
    }

    pub fn destroy_layer(&mut self, layer: LayerId) -> Result<()> {
        if self.layers.remove(&layer).is_some() {
            self.sprites.retain(|_, sprite| sprite.layer != layer);
        }
        Ok(())
    }

    pub fn create_sprite(&mut self, source: SpriteSource, init: SpriteInit) -> Result<ItemId> {
        if !self.layers.contains_key(&init.layer) {
            return Err(StaleHandle {
                kind: HandleKind::Layer,
                id: init.layer.raw(),
            }
            .into());
        }

        let id = ItemId(self.next_item_id);
        self.next_item_id += 1;
        let insertion_order = self.next_insertion_order;
        self.next_insertion_order += 1;
        self.sprites.insert(
            id,
            Sprite {
                source,
                layer: init.layer,
                z: init.z,
                position: init.position,
                scale: init.scale,
                color_mod: init.color_mod,
                insertion_order,
            },
        );
        Ok(id)
    }

    pub fn update_sprite(&mut self, item: ItemId, mutation: SpriteMutation) -> Result<()> {
        let sprite = self.sprites.get_mut(&item).ok_or(StaleHandle {
            kind: HandleKind::Item,
            id: item.raw(),
        })?;

        if let Some(source) = mutation.source {
            sprite.source = source;
        }
        if let Some(z) = mutation.z {
            sprite.z = z;
        }
        if let Some(position) = mutation.position {
            sprite.position = position;
        }
        if let Some(scale) = mutation.scale {
            sprite.scale = scale;
        }
        if let Some(color_mod) = mutation.color_mod {
            sprite.color_mod = color_mod;
        }
        Ok(())
    }

    pub fn destroy_item(&mut self, item: ItemId) -> Result<()> {
        self.sprites.remove(&item);
        Ok(())
    }

    pub fn prepare(&mut self) -> Result<()> {
        for sprite in self.sprites.values() {
            match &sprite.source {
                SpriteSource::Image(image) => image.finish_installing(),
                SpriteSource::AtlasRegion(region) => region.source_image().finish_installing(),
            }
        }
        self.atlas_regions.retain(|region| {
            let Some(inner) = region.upgrade() else {
                return false;
            };
            let region = AtlasRegion { inner };
            region.source_image().finish_installing();
            region.validate_if_possible();
            true
        });
        Ok(())
    }

    pub fn rebuild_gpu_state_from_cpu_mirrors(&mut self) -> Result<()> {
        Ok(())
    }

    pub fn render(&mut self) -> Result<()> {
        Ok(())
    }

    #[doc(hidden)]
    pub fn render_sprites(&self) -> Vec<RenderSprite> {
        let mut sprites = self
            .sprites
            .iter()
            .filter_map(|(item, sprite)| {
                let layer = self.layers.get(&sprite.layer)?;
                let (image, image_data, source_rect) = render_source(&sprite.source)?;
                Some((
                    layer.config.priority,
                    sprite.z,
                    sprite.insertion_order,
                    RenderSprite {
                        item: *item,
                        image,
                        image_data,
                        source_rect,
                        position: sprite.position,
                        size: (
                            source_rect.width as f32 * sprite.scale,
                            source_rect.height as f32 * sprite.scale,
                        ),
                        color_mod: sprite.color_mod,
                    },
                ))
            })
            .collect::<Vec<_>>();

        sprites.sort_by_key(|(priority, z, insertion_order, _)| (*priority, *z, *insertion_order));
        sprites
            .into_iter()
            .map(|(_, _, _, sprite)| sprite)
            .collect()
    }
}

fn render_source(source: &SpriteSource) -> Option<(Image, ImageData, AtlasRegionRect)> {
    match source {
        SpriteSource::Image(image) => {
            let image_data = image.ready_data()?;
            let (width, height) = image_data.dimensions();
            let source_rect = AtlasRegionRect::new(0, 0, width, height).ok()?;
            Some((image.clone(), image_data, source_rect))
        }
        SpriteSource::AtlasRegion(region) => {
            region.validate_if_possible();
            if !region.is_ready() {
                return None;
            }
            let image = region.source_image().clone();
            let image_data = image.ready_data()?;
            Some((image, image_data, region.rect()))
        }
    }
}

#[derive(Debug, Clone)]
struct Layer {
    config: LayerConfig,
}

#[derive(Debug, Clone)]
struct Sprite {
    source: SpriteSource,
    layer: LayerId,
    z: i32,
    position: (f32, f32),
    scale: f32,
    color_mod: Color,
    insertion_order: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RendererConfig {
    pub viewport: ViewportConfig,
    pub clear_color: Color,
}

impl Default for RendererConfig {
    fn default() -> Self {
        Self {
            viewport: ViewportConfig::default(),
            clear_color: Color::rgb(0.05, 0.06, 0.08),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewportConfig {
    pub size: (u32, u32),
}

impl Default for ViewportConfig {
    fn default() -> Self {
        Self { size: (640, 480) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const BLACK: Self = Self::rgba(0.0, 0.0, 0.0, 1.0);
    pub const WHITE: Self = Self::rgba(1.0, 1.0, 1.0, 1.0);

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self::rgba(r, g, b, 1.0)
    }
}

pub struct Audio {
    config: AudioConfig,
    backend: Box<dyn AudioBackend>,
    next_group_id: u64,
    next_playback_id: u64,
    groups: HashMap<AudioGroupId, AudioGroup>,
    playback_instances: HashMap<PlaybackHandle, PlaybackInstance>,
    pending_installs: HashMap<u64, (Sound, SoundData)>,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl Audio {
    pub fn new(config: AudioConfig) -> Result<Self> {
        Self::with_backend(config, Box::new(SilentAudioBackend::default()))
    }

    pub fn with_backend(config: AudioConfig, backend: Box<dyn AudioBackend>) -> Result<Self> {
        Ok(Self {
            config,
            backend,
            next_group_id: 1,
            next_playback_id: 1,
            groups: HashMap::new(),
            playback_instances: HashMap::new(),
            pending_installs: HashMap::new(),
            _not_send_sync: PhantomData,
        })
    }

    pub fn config(&self) -> AudioConfig {
        self.config
    }

    pub fn prepare(&mut self) -> Result<()> {
        for (sound_id, result) in self.backend.poll_installs() {
            if let Some((sound, data)) = self.pending_installs.remove(&sound_id) {
                match result {
                    Ok(backend_id) => sound.set_ready(data, backend_id),
                    Err(error) => sound.set_failed(error),
                }
            }
        }

        let handles = self.playback_instances.keys().copied().collect::<Vec<_>>();
        for handle in handles {
            self.start_playback_if_ready(handle)?;
        }
        Ok(())
    }

    pub fn fill(&mut self, buffer: &mut [i16]) {
        self.backend.fill(buffer);
    }

    #[doc(hidden)]
    pub fn install_sound(&mut self, sound: &Sound, data: SoundData) -> Result<()> {
        match self.backend.install_sound(sound.id(), &data.payload)? {
            BackendInstall::Ready(backend_id) => sound.set_ready(data, backend_id),
            BackendInstall::Pending => {
                self.pending_installs
                    .insert(sound.id(), (sound.clone(), data));
            }
        }
        Ok(())
    }

    pub fn create_sound(&mut self, payload: SoundPayload) -> Result<Sound> {
        let sound = Sound::loading();
        self.install_sound(&sound, SoundData { payload })?;
        Ok(sound)
    }

    pub fn create_group(&mut self) -> Result<AudioGroupId> {
        let id = AudioGroupId(self.next_group_id);
        self.next_group_id += 1;
        self.groups.insert(id, AudioGroup);
        Ok(id)
    }

    pub fn destroy_group(&mut self, group: AudioGroupId) -> Result<()> {
        if self.groups.remove(&group).is_some() {
            let handles = self
                .playback_instances
                .iter()
                .filter_map(|(handle, playback)| {
                    (playback.params.group == Some(group)).then_some(*handle)
                })
                .collect::<Vec<_>>();
            for handle in handles {
                self.stop(handle);
            }
        }
        Ok(())
    }

    pub fn stop_group(&mut self, group: AudioGroupId) -> Result<()> {
        if !self.groups.contains_key(&group) {
            return Err(StaleHandle {
                kind: HandleKind::AudioGroup,
                id: group.raw(),
            }
            .into());
        }

        let handles = self
            .playback_instances
            .iter()
            .filter_map(|(handle, playback)| {
                (playback.params.group == Some(group)).then_some(*handle)
            })
            .collect::<Vec<_>>();
        for handle in handles {
            self.stop(handle);
        }
        Ok(())
    }

    pub fn play(&mut self, sound: &Sound, params: PlayParams) -> Result<PlaybackHandle> {
        if let Some(group) = params.group {
            if !self.groups.contains_key(&group) {
                return Err(StaleHandle {
                    kind: HandleKind::AudioGroup,
                    id: group.raw(),
                }
                .into());
            }
        }

        let handle = PlaybackHandle(self.next_playback_id);
        self.next_playback_id += 1;
        self.playback_instances.insert(
            handle,
            PlaybackInstance {
                sound: sound.clone(),
                params,
                backend_playback: None,
                finished: false,
            },
        );
        self.start_playback_if_ready(handle)?;
        Ok(handle)
    }

    pub fn stop(&mut self, handle: PlaybackHandle) {
        if let Some(playback) = self.playback_instances.remove(&handle) {
            if let Some(backend_playback) = playback.backend_playback {
                self.backend.stop(backend_playback);
            }
        }
    }

    pub fn set_params(&mut self, handle: PlaybackHandle, params: PlayParams) -> Result<()> {
        let Some(playback) = self.playback_instances.get_mut(&handle) else {
            return Ok(());
        };
        playback.params = params;
        if let Some(backend_playback) = playback.backend_playback {
            self.backend
                .set_params(backend_playback, &playback.params)?;
        }
        Ok(())
    }

    fn start_playback_if_ready(&mut self, handle: PlaybackHandle) -> Result<()> {
        let Some(playback) = self.playback_instances.get_mut(&handle) else {
            return Ok(());
        };
        if playback.backend_playback.is_some() || playback.finished {
            return Ok(());
        }

        if let Some(backend_id) = playback.sound.backend_id() {
            match self.backend.play(backend_id, &playback.params)? {
                BackendPlay::Started(backend_playback) => {
                    playback.backend_playback = Some(backend_playback)
                }
                BackendPlay::Suppressed => playback.finished = true,
            }
            return Ok(());
        }

        if playback.sound.error().is_some() {
            playback.finished = true;
        }
        Ok(())
    }
}

impl fmt::Debug for Audio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Audio")
            .field("config", &self.config)
            .field("groups", &self.groups.len())
            .field("playback_instances", &self.playback_instances.len())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
struct AudioGroup;

#[derive(Debug, Clone)]
struct PlaybackInstance {
    sound: Sound,
    params: PlayParams,
    backend_playback: Option<BackendPlaybackId>,
    finished: bool,
}

#[derive(Debug, Default)]
struct SilentAudioBackend {
    next_playback_id: u64,
}

impl AudioBackend for SilentAudioBackend {
    fn install_sound(&mut self, sound_id: u64, _payload: &SoundPayload) -> Result<BackendInstall> {
        Ok(BackendInstall::Ready(BackendSoundId::new(sound_id)))
    }

    fn play(&mut self, _sound: BackendSoundId, _params: &PlayParams) -> Result<BackendPlay> {
        self.next_playback_id += 1;
        Ok(BackendPlay::Started(BackendPlaybackId::new(
            self.next_playback_id,
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{GameAdapter, HostAdapter};

    struct TestGame {
        frames: u64,
    }

    impl Game for TestGame {
        fn new(ctx: &mut FrameContext<'_>) -> Result<Self> {
            ctx.renderer.set_clear_color(Color::rgb(0.1, 0.2, 0.3));
            Ok(Self { frames: 0 })
        }

        fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> Result<()> {
            self.frames += 1;
            Ok(())
        }
    }

    #[test]
    fn adapter_constructs_and_frames_game() -> Result<()> {
        let input = SampledInputs::default();
        let mut assets = Assets::new();
        let mut renderer = Renderer::new(RendererConfig::default())?;
        let mut audio = Audio::new(AudioConfig::default())?;
        let mut effects = Vec::new();
        let mut ctx = FrameContext {
            frame: 0,
            dt: Duration::ZERO,
            input: &input,
            assets: &mut assets,
            renderer: &mut renderer,
            audio: &mut audio,
            host_effects: &mut effects,
        };
        let mut adapter = GameAdapter::<TestGame>::new(&mut ctx)?;
        adapter.frame(&mut ctx)?;
        assert_eq!(ctx.renderer.clear_color(), Color::rgb(0.1, 0.2, 0.3));
        Ok(())
    }

    #[test]
    fn button_state_tracks_down_pressed_released_edges() {
        let pressed = ButtonState::from_down_transition(false, true);
        assert!(pressed.is_down());
        assert!(pressed.pressed());
        assert!(!pressed.released());

        let held = ButtonState::from_down_transition(true, true);
        assert!(held.is_down());
        assert!(!held.pressed());
        assert!(!held.released());

        let released = ButtonState::from_down_transition(true, false);
        assert!(!released.is_down());
        assert!(!released.pressed());
        assert!(released.released());
    }

    #[test]
    fn default_input_snapshots_are_empty() {
        let input = SampledInputs::default();
        assert!(!input.system().start().is_down());
        assert!(!input.players().player0().up().is_down());
        assert!(!input.pointer().is_inside());
        assert_eq!(input.pointer().position(), None);
        assert!(input.text().is_empty());
        assert!(!input.action("missing").is_down());
    }

    #[test]
    fn player_slots_are_bounded() {
        let players = PlayerInputSet::default();
        assert!(players.player(0).is_some());
        assert!(players.player(PLAYER_SLOTS - 1).is_some());
        assert!(players.player(PLAYER_SLOTS).is_none());
    }

    #[test]
    fn pointer_snapshot_clears_outside_position_and_delta() {
        let pointer = PointerInputSnapshot::new(
            false,
            Some((10.0, 20.0)),
            (3.0, 4.0),
            ButtonState::from_down_transition(true, false),
        );
        assert!(!pointer.is_inside());
        assert_eq!(pointer.position(), None);
        assert_eq!(pointer.delta(), (0.0, 0.0));
        assert!(pointer.primary().released());
    }

    #[test]
    fn action_resolver_aggregates_controls_and_edges() {
        const BINDINGS: &[InputBinding] = &[
            InputBinding::player("jump", 0, PlayerButton::ActionSouth),
            InputBinding::system("jump", SystemButton::Start),
            InputBinding::player("never", PLAYER_SLOTS, PlayerButton::ActionSouth),
        ];

        let mut resolver = InputResolver::new(InputConfig::new(BINDINGS));
        let mut player0 = PlayerInputSnapshot::default();
        player0.set_button(
            PlayerButton::ActionSouth,
            ButtonState::from_down_transition(false, true),
        );
        let mut players = [PlayerInputSnapshot::default(); PLAYER_SLOTS];
        players[0] = player0;

        let first = resolver.resolve(SampledInputs::from_snapshots(
            SystemInputSnapshot::default(),
            PlayerInputSet::new(players),
            PointerInputSnapshot::default(),
            TextInputSnapshot,
        ));
        assert!(first.action("jump").is_down());
        assert!(first.action("jump").pressed());
        assert!(!first.action("never").is_down());
        assert!(!first.action("missing").is_down());

        let second = resolver.resolve(SampledInputs::from_snapshots(
            SystemInputSnapshot::default(),
            PlayerInputSet::new(players),
            PointerInputSnapshot::default(),
            TextInputSnapshot,
        ));
        assert!(second.action("jump").is_down());
        assert!(!second.action("jump").pressed());

        let released = resolver.resolve(SampledInputs::default());
        assert!(!released.action("jump").is_down());
        assert!(released.action("jump").released());
    }

    #[test]
    fn load_channels_are_one_shot() {
        let mut assets = Assets::new();
        assert!(assets.load_channels().is_some());
        assert!(assets.load_channels().is_none());
    }

    #[test]
    fn image_loads_are_deduplicated_by_path() {
        let mut assets = Assets::new();
        let channels = assets.load_channels().expect("channels");
        let first = assets.load_image("sprite.png");
        let second = assets.load_image("sprite.png");
        assert_eq!(first.id(), second.id());

        let requests = channels.requests.try_iter().collect::<Vec<_>>();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].path, "sprite.png");
        assert_eq!(requests[0].kind, AssetKind::Image);
    }

    #[test]
    fn sound_loads_are_deduplicated_by_path_and_type() {
        let mut assets = Assets::new();
        let channels = assets.load_channels().expect("channels");
        let first = assets.load_audio("jump.ogg");
        let second = assets.load_audio("jump.ogg");
        assert_eq!(first.id(), second.id());

        let requests = channels.requests.try_iter().collect::<Vec<_>>();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].path, "jump.ogg");
        assert_eq!(requests[0].kind, AssetKind::Sound);
    }

    #[test]
    fn image_and_sound_loads_with_same_path_are_distinct() {
        let mut assets = Assets::new();
        let channels = assets.load_channels().expect("channels");
        let _image = assets.load_image("shared.ogg");
        let _sound = assets.load_audio("shared.ogg");

        let requests = channels.requests.try_iter().collect::<Vec<_>>();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].kind, AssetKind::Image);
        assert_eq!(requests[1].kind, AssetKind::Sound);
    }

    #[test]
    fn play_on_loading_sound_starts_after_install() -> Result<()> {
        let mut assets = Assets::new();
        let channels = assets.load_channels().expect("channels");
        let sound = assets.load_audio("jump.ogg");
        let request = channels.requests.recv().expect("request");
        let mut audio = Audio::new(AudioConfig::default())?;
        let handle = audio.play(&sound, PlayParams::default())?;
        assert!(audio
            .playback_instances
            .get(&handle)
            .unwrap()
            .backend_playback
            .is_none());

        channels.completions.send(CompletedLoad {
            id: request.id,
            result: Ok(LoadedAsset::Sound(SoundData::encoded(
                vec![1, 2, 3],
                "audio/ogg",
            )?)),
        })?;
        assets.prepare()?;
        assets.prepare_audio(&mut audio)?;
        audio.prepare()?;
        assert!(sound.is_ready());
        assert!(audio
            .playback_instances
            .get(&handle)
            .unwrap()
            .backend_playback
            .is_some());
        Ok(())
    }

    #[test]
    fn failed_sound_play_is_silent_no_op() -> Result<()> {
        let mut assets = Assets::new();
        let channels = assets.load_channels().expect("channels");
        let sound = assets.load_audio("missing.ogg");
        let request = channels.requests.recv().expect("request");
        let mut audio = Audio::new(AudioConfig::default())?;
        let handle = audio.play(&sound, PlayParams::default())?;

        channels
            .completions
            .send(CompletedLoad::failed(&request, "missing"))?;
        assets.prepare()?;
        audio.prepare()?;
        let playback = audio.playback_instances.get(&handle).unwrap();
        assert!(playback.finished);
        assert!(playback.backend_playback.is_none());
        Ok(())
    }

    #[test]
    fn stale_audio_group_rejects_play() -> Result<()> {
        let mut audio = Audio::new(AudioConfig::default())?;
        let sound = audio.create_sound(SoundPayload::Encoded {
            bytes: vec![1, 2, 3],
            mime: "audio/ogg",
        })?;
        let group = audio.create_group()?;
        audio.destroy_group(group)?;

        let error = audio
            .play(
                &sound,
                PlayParams {
                    group: Some(group),
                    ..PlayParams::default()
                },
            )
            .expect_err("destroyed group should be stale");
        assert!(error.downcast_ref::<StaleHandle>().is_some());
        Ok(())
    }

    #[test]
    fn looping_play_params_are_retained() -> Result<()> {
        let mut audio = Audio::new(AudioConfig::default())?;
        let sound = audio.create_sound(SoundPayload::Encoded {
            bytes: vec![1, 2, 3],
            mime: "audio/ogg",
        })?;
        let handle = audio.play(
            &sound,
            PlayParams {
                looping: true,
                ..PlayParams::default()
            },
        )?;
        assert!(
            audio
                .playback_instances
                .get(&handle)
                .unwrap()
                .params
                .looping
        );
        Ok(())
    }

    #[test]
    fn failed_load_marks_image_failed() -> Result<()> {
        let mut assets = Assets::new();
        let channels = assets.load_channels().expect("channels");
        let image = assets.load_image("missing.png");
        let request = channels.requests.recv().expect("request");
        channels
            .completions
            .send(CompletedLoad::failed(&request, "missing"))?;
        assets.prepare()?;
        assert_eq!(image.error().as_deref(), Some("missing"));
        Ok(())
    }

    #[test]
    fn invalid_png_completion_marks_image_failed() -> Result<()> {
        let mut assets = Assets::new();
        let channels = assets.load_channels().expect("channels");
        let image = assets.load_image("bad.png");
        let request = channels.requests.recv().expect("request");
        channels
            .completions
            .send(decode_load_request(&request, b"not a png".to_vec()))?;
        assets.prepare()?;
        assert!(image
            .error()
            .expect("image should be failed")
            .contains("failed to decode PNG"));
        Ok(())
    }

    #[test]
    fn sprite_from_loading_image_appears_after_prepare() -> Result<()> {
        let mut assets = Assets::new();
        let channels = assets.load_channels().expect("channels");
        let image = assets.load_image("sprite.png");
        let request = channels.requests.recv().expect("request");

        let mut renderer = Renderer::new(RendererConfig::default())?;
        let layer = renderer.create_layer(LayerConfig::default())?;
        renderer.create_sprite(SpriteSource::Image(image.clone()), SpriteInit::new(layer))?;
        assert!(renderer.render_sprites().is_empty());

        channels.completions.send(CompletedLoad {
            id: request.id,
            result: Ok(LoadedAsset::Image(ImageData::rgba8(
                1,
                1,
                vec![255, 255, 255, 255],
            )?)),
        })?;
        assets.prepare()?;
        assert!(renderer.render_sprites().is_empty());
        renderer.prepare()?;
        assert_eq!(renderer.render_sprites().len(), 1);
        Ok(())
    }

    #[test]
    fn atlas_region_rect_rejects_zero_dimensions() {
        assert!(AtlasRegionRect::new(0, 0, 0, 16).is_err());
        assert!(AtlasRegionRect::new(0, 0, 16, 0).is_err());
    }

    #[test]
    fn ready_image_atlas_region_bounds_are_validated_synchronously() -> Result<()> {
        let mut renderer = Renderer::new(RendererConfig::default())?;
        let image = renderer.create_image(ImageData::rgba8(16, 16, vec![255; 16 * 16 * 4])?)?;
        let atlas = renderer.create_atlas(image)?;
        let error = renderer
            .atlas_region(&atlas, AtlasRegionRect::new(12, 0, 8, 8)?)
            .expect_err("out-of-bounds ready region should fail synchronously");
        assert!(error.to_string().contains("exceeds source image bounds"));
        Ok(())
    }

    #[test]
    fn atlas_region_from_loading_image_validates_after_prepare() -> Result<()> {
        let mut assets = Assets::new();
        let channels = assets.load_channels().expect("channels");
        let image = assets.load_image("sheet.png");
        let request = channels.requests.recv().expect("request");

        let mut renderer = Renderer::new(RendererConfig::default())?;
        let layer = renderer.create_layer(LayerConfig::default())?;
        let atlas = renderer.create_atlas(image.clone())?;
        let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(16, 0, 16, 16)?)?;
        renderer.create_sprite(
            SpriteSource::AtlasRegion(region.clone()),
            SpriteInit::new(layer),
        )?;

        assert!(!region.is_ready());
        assert!(renderer.render_sprites().is_empty());
        channels.completions.send(CompletedLoad {
            id: request.id,
            result: Ok(LoadedAsset::Image(ImageData::rgba8(
                32,
                16,
                vec![255; 32 * 16 * 4],
            )?)),
        })?;
        assets.prepare()?;
        renderer.prepare()?;

        assert!(region.is_ready());
        let sprites = renderer.render_sprites();
        assert_eq!(sprites.len(), 1);
        assert_eq!(sprites[0].source_rect, AtlasRegionRect::new(16, 0, 16, 16)?);
        assert_eq!(sprites[0].size, (16.0, 16.0));
        Ok(())
    }

    #[test]
    fn invalid_pending_atlas_region_becomes_stable_failed_region() -> Result<()> {
        let mut assets = Assets::new();
        let channels = assets.load_channels().expect("channels");
        let image = assets.load_image("sheet.png");
        let request = channels.requests.recv().expect("request");

        let mut renderer = Renderer::new(RendererConfig::default())?;
        let layer = renderer.create_layer(LayerConfig::default())?;
        let atlas = renderer.create_atlas(image.clone())?;
        let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(24, 0, 16, 16)?)?;
        renderer.create_sprite(
            SpriteSource::AtlasRegion(region.clone()),
            SpriteInit::new(layer),
        )?;

        channels.completions.send(CompletedLoad {
            id: request.id,
            result: Ok(LoadedAsset::Image(ImageData::rgba8(
                32,
                16,
                vec![255; 32 * 16 * 4],
            )?)),
        })?;
        assets.prepare()?;
        renderer.prepare()?;
        renderer.prepare()?;

        assert!(region.is_failed());
        assert!(region
            .error()
            .unwrap()
            .contains("exceeds source image bounds"));
        assert!(renderer.render_sprites().is_empty());
        Ok(())
    }

    #[test]
    fn failed_source_image_fails_pending_atlas_region() -> Result<()> {
        let mut assets = Assets::new();
        let channels = assets.load_channels().expect("channels");
        let image = assets.load_image("missing.png");
        let request = channels.requests.recv().expect("request");

        let mut renderer = Renderer::new(RendererConfig::default())?;
        let atlas = renderer.create_atlas(image.clone())?;
        let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(0, 0, 16, 16)?)?;
        channels
            .completions
            .send(CompletedLoad::failed(&request, "missing"))?;
        assets.prepare()?;
        renderer.prepare()?;

        assert!(region.is_failed());
        assert_eq!(
            region.error().as_deref(),
            Some("atlas source image failed: missing")
        );
        Ok(())
    }

    #[test]
    fn sprite_source_mutates_between_atlas_regions() -> Result<()> {
        let mut renderer = Renderer::new(RendererConfig::default())?;
        let layer = renderer.create_layer(LayerConfig::default())?;
        let image = renderer.create_image(ImageData::rgba8(32, 16, vec![255; 32 * 16 * 4])?)?;
        let atlas = renderer.create_atlas(image)?;
        let first = renderer.atlas_region(&atlas, AtlasRegionRect::new(0, 0, 16, 16)?)?;
        let second = renderer.atlas_region(&atlas, AtlasRegionRect::new(16, 0, 16, 16)?)?;
        let item =
            renderer.create_sprite(SpriteSource::AtlasRegion(first), SpriteInit::new(layer))?;

        let mut mutation = SpriteMutation::new();
        mutation.set_source(SpriteSource::AtlasRegion(second));
        renderer.update_sprite(item, mutation)?;

        let sprites = renderer.render_sprites();
        assert_eq!(sprites.len(), 1);
        assert_eq!(sprites[0].source_rect, AtlasRegionRect::new(16, 0, 16, 16)?);
        Ok(())
    }

    #[test]
    fn sprites_render_in_layer_z_insertion_order() -> Result<()> {
        let mut renderer = Renderer::new(RendererConfig::default())?;
        let back = renderer.create_layer(LayerConfig { priority: 0 })?;
        let front = renderer.create_layer(LayerConfig { priority: 10 })?;
        let image = renderer.create_image(ImageData::rgba8(1, 1, vec![255, 255, 255, 255])?)?;

        let mut front_init = SpriteInit::new(front);
        front_init.z = -100;
        let front_item = renderer.create_sprite(SpriteSource::Image(image.clone()), front_init)?;

        let mut back_second = SpriteInit::new(back);
        back_second.z = 5;
        let back_second_item =
            renderer.create_sprite(SpriteSource::Image(image.clone()), back_second)?;

        let mut back_first = SpriteInit::new(back);
        back_first.z = 5;
        let back_first_item = renderer.create_sprite(SpriteSource::Image(image), back_first)?;

        let ordered = renderer.render_sprites();
        assert_eq!(ordered[0].item, back_second_item);
        assert_eq!(ordered[1].item, back_first_item);
        assert_eq!(ordered[2].item, front_item);
        Ok(())
    }

    #[test]
    fn destroy_layer_cascades_and_destroy_is_idempotent() -> Result<()> {
        let mut renderer = Renderer::new(RendererConfig::default())?;
        let layer = renderer.create_layer(LayerConfig::default())?;
        let image = renderer.create_image(ImageData::rgba8(1, 1, vec![255, 255, 255, 255])?)?;
        let item = renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
        renderer.destroy_layer(layer)?;
        renderer.destroy_layer(layer)?;
        renderer.destroy_item(item)?;
        let error = renderer
            .update_sprite(item, SpriteMutation::new())
            .expect_err("update should fail after cascade");
        assert!(error.downcast_ref::<StaleHandle>().is_some());
        Ok(())
    }
}
