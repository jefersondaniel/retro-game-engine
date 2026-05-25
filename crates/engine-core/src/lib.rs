use std::collections::HashMap;
use std::fmt;
use std::io::{Read, Seek};
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub mod host;

pub type Result<T> = anyhow::Result<T>;

static NEXT_IMAGE_ID: AtomicU64 = AtomicU64::new(1);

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
        let Some(image) = self.images_by_request.get(&completed.id) else {
            return;
        };

        match completed.result {
            Ok(LoadedAsset::Image(data)) => image.set_installing(data),
            Err(error) => image.set_failed(error),
        }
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
    pub position: (f32, f32),
    pub scale: f32,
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
}

#[derive(Debug)]
pub struct Renderer {
    clear_color: Color,
    next_layer_id: u64,
    next_item_id: u64,
    next_insertion_order: u64,
    layers: HashMap<LayerId, Layer>,
    sprites: HashMap<ItemId, Sprite>,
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
            }
        }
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
                let SpriteSource::Image(image) = &sprite.source;
                let image_data = image.ready_data()?;
                Some((
                    layer.config.priority,
                    sprite.z,
                    sprite.insertion_order,
                    RenderSprite {
                        item: *item,
                        image: image.clone(),
                        image_data,
                        position: sprite.position,
                        scale: sprite.scale,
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

#[derive(Debug)]
pub struct Audio {
    config: AudioConfig,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl Audio {
    pub fn new(config: AudioConfig) -> Result<Self> {
        Ok(Self {
            config,
            _not_send_sync: PhantomData,
        })
    }

    pub fn config(&self) -> AudioConfig {
        self.config
    }

    pub fn prepare(&mut self) -> Result<()> {
        Ok(())
    }

    pub fn fill(&mut self, buffer: &mut [i16]) {
        buffer.fill(0);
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
