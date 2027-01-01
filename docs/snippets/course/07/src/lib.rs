// ANCHOR: game
// ANCHOR: imports
use engine::prelude::*;
// ANCHOR_END: imports

// ANCHOR: menu-keys
const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
    KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back),
];
// ANCHOR_END: menu-keys

// ANCHOR: movement-touch
const SPEED: f32 = 300.0;

fn direction(ctx: &FrameContext<'_>) -> f32 {
    // ANCHOR: touch-walk
    let pointer = ctx.input.pointer();

    if pointer.primary().is_down() {
        if let Some(position) = pointer.position() {
            if position.y >= 296.0 {
                return if position.x < 320.0 { -1.0 } else { 1.0 };
            }
        }
    }
    // ANCHOR_END: touch-walk

    let player = ctx.input.players().p1();
    let mut direction = 0.0;
    if player.left().is_down() {
        direction -= 1.0;
    }
    if player.right().is_down() {
        direction += 1.0;
    }
    direction
}

fn move_x(x: f32, direction: f32, seconds: f32, width: f32) -> f32 {
    (x + direction * SPEED * seconds).clamp(64.0, width - 64.0)
}
// ANCHOR_END: movement-touch

// ANCHOR: image-ready
fn image_ready(ctx: &FrameContext<'_>, image: Image, path: &str) -> anyhow::Result<bool> {
    if let Some(error) = ctx.renderer.image_error(image)? {
        anyhow::bail!("Could not load {path}: {error}");
    }
    Ok(ctx.renderer.image_status(image)? == ResourceStatus::Ready)
}
// ANCHOR_END: image-ready

// ANCHOR: walker
const SHEET: &str = "assets/characters/spritesheet-characters-default.png";

struct Walker {
    image: Image,
    item: ItemId,
    idle: SpriteRegion,
    steps: [SpriteRegion; 2],
    phase: f32,
}

impl Walker {
    fn new(ctx: &mut FrameContext<'_>, layer: LayerId) -> anyhow::Result<Self> {
        let image = ctx.assets.load_image(SHEET);
        let sheet = ctx.renderer.create_sprite_sheet(image)?;

        let mut cut = |x, y| -> anyhow::Result<SpriteRegion> {
            ctx.renderer
                .sprite_region(&sheet, SpriteRegionRect::new(x, y, 128, 128)?)
        };

        let idle = cut(645, 0)?;
        let steps = [cut(0, 129)?, cut(129, 129)?];

        let item = ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(idle),
            SpriteInit::new(layer)
                .position(vec2(96.0, 168.0))
                .origin(vec2(64.0, 0.0))
                .z(1),
        )?;

        Ok(Self {
            image,
            item,
            idle,
            steps,
            phase: 0.0,
        })
    }

    fn ready(&self, ctx: &FrameContext<'_>) -> anyhow::Result<bool> {
        if !image_ready(ctx, self.image, SHEET)? {
            return Ok(false);
        }
        for picture in [self.idle, self.steps[0], self.steps[1]] {
            if let Some(error) = ctx.renderer.sprite_region_error(picture)? {
                anyhow::bail!("Could not cut a walking picture from {SHEET}: {error}");
            }
            if ctx.renderer.sprite_region_status(picture)? != ResourceStatus::Ready {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn draw(
        &mut self,
        ctx: &mut FrameContext<'_>,
        old_x: f32,
        x: f32,
        seconds: f32,
    ) -> anyhow::Result<()> {
        let picture = if x == old_x {
            self.phase = 0.0;
            self.idle
        } else {
            self.phase = (self.phase + seconds) % 0.30;
            if self.phase < 0.15 {
                self.steps[0]
            } else {
                self.steps[1]
            }
        };

        let mut change = SpriteMutation::new()
            .position(vec2(x, 168.0))
            .source(SpriteSource::SpriteRegion(picture));

        if x != old_x {
            change = change.flip_h(x < old_x);
        }
        ctx.renderer.update_sprite(self.item, change)
    }
}
// ANCHOR_END: walker

// ANCHOR: text
const FONT: &str = "assets/fonts/kenney_pixel.ttf";

fn font_ready(ctx: &FrameContext<'_>, font: Font) -> anyhow::Result<bool> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("Could not load {FONT}: {error}");
    }
    Ok(ctx.renderer.font_status(font)? == ResourceStatus::Ready)
}

fn label(
    ctx: &mut FrameContext<'_>,
    font: Font,
    layer: LayerId,
    text: &str,
    position: Vec2,
    size: u32,
) -> anyhow::Result<ItemId> {
    ctx.renderer.create_text(
        TextInit::new(font, layer)
            .text(text)
            .position(position)
            .font_size_px(size)
            .color(Color::rgb(0.08, 0.12, 0.20))
            .options(TextOptions::default().align(TextAlign::Center)),
    )
}
// ANCHOR_END: text

// ANCHOR: sound
const PING: &str = "assets/sounds/coin.wav";

fn play_coin(ctx: &mut FrameContext<'_>, sound: Sound) -> anyhow::Result<()> {
    if let Some(error) = ctx.audio.sound_error(sound)? {
        engine::log::warn!("Could not load {PING}: {error}");
        return Ok(());
    }

    if ctx.audio.is_unlocked() && ctx.audio.sound_status(sound)? == ResourceStatus::Ready {
        if let Err(error) = ctx.audio.play(sound, PlayParams::default()) {
            engine::log::warn!("Could not play {PING}: {error}");
        }
    }
    Ok(())
}
// ANCHOR_END: sound

// ANCHOR: long-route
const WIDTH: f32 = 3840.0;
const COINS: &[f32] = &[480.0, 192.0, 1216.0, 1792.0, 1408.0, 2688.0, 3680.0, 3328.0];
// ANCHOR_END: long-route

// ANCHOR: collision
fn touching(player_x: f32, coin_x: f32) -> bool {
    (player_x - coin_x).abs() < 48.0
}

fn coin_position(x: f32) -> Vec2 {
    vec2(x, 210.0)
}
// ANCHOR_END: collision

// ANCHOR: run-timed
const LIMIT: f32 = 25.0;

#[derive(Clone, Copy)]
struct Run {
    x: f32,
    taken: usize,
    elapsed: f32,
}

impl Run {
    fn new() -> Self {
        Self {
            x: 96.0,
            taken: 0,
            elapsed: 0.0,
        }
    }

    fn won(&self) -> bool {
        self.taken == COINS.len()
    }

    fn lost(&self) -> bool {
        !self.won() && self.elapsed >= LIMIT
    }

    fn advance(&mut self, direction: f32, seconds: f32) {
        if self.won() || self.lost() {
            return;
        }

        self.elapsed += seconds;
        if self.lost() {
            return;
        }

        self.x = move_x(self.x, direction, seconds, WIDTH);
        if touching(self.x, COINS[self.taken]) {
            self.taken += 1;
        }
    }

    fn seconds_left(&self) -> u32 {
        (LIMIT - self.elapsed).max(0.0).ceil() as u32
    }

    fn tenths(&self) -> u32 {
        (self.elapsed * 10.0).ceil() as u32
    }

    fn score(&self) -> String {
        if self.won() {
            return format!("All {} coins!", self.taken);
        }

        let hint = if COINS[self.taken] < self.x {
            "LEFT"
        } else {
            "RIGHT"
        };

        format!(
            "Coins {}/{}    {hint}    {} s",
            self.taken,
            COINS.len(),
            self.seconds_left(),
        )
    }
}

fn time_text(tenths: u32) -> String {
    format!("{}.{} s", tenths / 10, tenths % 10)
}
// ANCHOR_END: run-timed

// ANCHOR: art-large
const COIN: &str = "assets/tiles/coin_gold.png";
const GRASS: &str = "assets/tiles/terrain_grass_block_top.png";
const BUSH: &str = "assets/tiles/bush.png";

struct Art {
    atlas: Atlas,
    world: LayerId,
    coin: Image,
    grass: Image,
    bush: Image,
}

impl Art {
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let atlas = ctx.renderer.create_atlas()?;
        let grass = ctx.assets.load_image_in(atlas, GRASS);
        let bush = ctx.assets.load_image_in(atlas, BUSH);
        let coin = ctx.assets.load_image_in(atlas, COIN);
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;

        for column in 0..60 {
            let x = column as f32 * 64.0;
            ctx.renderer.create_sprite(
                SpriteSource::Image(grass),
                SpriteInit::new(world).position(vec2(x, 296.0)),
            )?;

            if column % 4 == 1 {
                ctx.renderer.create_sprite(
                    SpriteSource::Image(bush),
                    SpriteInit::new(world).position(vec2(x, 232.0)),
                )?;
            }
        }

        Ok(Self {
            atlas,
            world,
            coin,
            grass,
            bush,
        })
    }

    fn ready(&self, ctx: &FrameContext<'_>) -> anyhow::Result<bool> {
        Ok(image_ready(ctx, self.coin, COIN)?
            && image_ready(ctx, self.grass, GRASS)?
            && image_ready(ctx, self.bush, BUSH)?)
    }
}

fn camera_left(x: f32) -> f32 {
    (x - 320.0).clamp(0.0, WIDTH - 640.0)
}
// ANCHOR_END: art-large

// ANCHOR: level
struct Level {
    art: Art,
    actors: LayerId,
    hud: LayerId,
    walker: Walker,
    coin: ItemId,
    score: ItemId,
    run: Run,
    started: bool,
}

impl Level {
    fn new(ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<Self> {
        let art = Art::new(ctx)?;
        let actors = ctx.renderer.create_layer(LayerConfig { priority: 1 })?;
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;

        let walker = Walker::new(ctx, actors)?;
        let coin = ctx.renderer.create_sprite(
            SpriteSource::Image(art.coin),
            SpriteInit::new(actors)
                .position(coin_position(COINS[0]))
                .origin(vec2(32.0, 0.0)),
        )?;

        let score = label(ctx, font, hud, "Loading...", vec2(320.0, 12.0), 30)?;

        let level = Self {
            art,
            actors,
            hud,
            walker,
            coin,
            score,
            run: Run::new(),
            started: false,
        };
        level.controls(ctx, font)?;
        Ok(level)
    }

    fn ready(&self, ctx: &FrameContext<'_>, font: Font) -> anyhow::Result<bool> {
        Ok(font_ready(ctx, font)? && self.walker.ready(ctx)? && self.art.ready(ctx)?)
    }

    fn show_score(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer
            .update_text(self.score, TextMutation::new().text(self.run.score()))
    }

    fn pickup(&self, ctx: &mut FrameContext<'_>, ping: Sound) -> anyhow::Result<()> {
        play_coin(ctx, ping)?;

        let change = if self.run.won() {
            SpriteMutation::new().visible(false)
        } else {
            SpriteMutation::new().position(coin_position(COINS[self.run.taken]))
        };
        ctx.renderer.update_sprite(self.coin, change)
    }
}
// ANCHOR_END: level

// ANCHOR: level-touch
impl Level {
    // ANCHOR: touch-labels
    fn controls(&self, ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<()> {
        label(ctx, font, self.hud, "MENU", vec2(570.0, 14.0), 26)?;
        label(ctx, font, self.hud, "LEFT", vec2(160.0, 322.0), 30)?;
        label(ctx, font, self.hud, "RIGHT", vec2(480.0, 322.0), 30)?;
        Ok(())
    }
    // ANCHOR_END: touch-labels

    fn follow(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let left = camera_left(self.run.x);
        let camera = Transform2D::translation(vec2(-left, 0.0));
        ctx.renderer.set_layer_transform(self.art.world, camera)?;
        ctx.renderer.set_layer_transform(self.actors, camera)
    }
}
// ANCHOR_END: level-touch

// ANCHOR: collect-timed
impl Level {
    fn update(
        &mut self,
        ctx: &mut FrameContext<'_>,
        font: Font,
        ping: Sound,
    ) -> anyhow::Result<()> {
        if !self.started {
            if self.ready(ctx, font)? {
                self.started = true;
                self.show_score(ctx)?;
            }
            return Ok(());
        }

        if !ctx.focused || self.run.won() || self.run.lost() {
            return Ok(());
        }

        let old = self.run;
        let seconds = ctx.dt.as_secs_f32();
        self.run.advance(direction(ctx), seconds);
        self.walker.draw(ctx, old.x, self.run.x, seconds)?;

        if self.run.taken != old.taken {
            self.pickup(ctx, ping)?;
        }
        if self.run.taken != old.taken || self.run.seconds_left() != old.seconds_left() {
            self.show_score(ctx)?;
        }

        self.follow(ctx)
    }
}
// ANCHOR_END: collect-timed

// ANCHOR: release-large
impl Level {
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.destroy_layer(self.art.world)?;
        ctx.renderer.destroy_layer(self.actors)?;
        ctx.renderer.destroy_layer(self.hud)?;
        ctx.renderer.unload_image(self.walker.image)?;
        ctx.renderer.destroy_atlas(self.art.atlas)
    }
}
// ANCHOR_END: release-large

// ANCHOR: screens
struct Menu {
    layer: LayerId,
    picture: Image,
}

enum Screen {
    Menu(Menu),
    Playing(Level, Sound),
}

impl Screen {
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        match self {
            Screen::Menu(menu) => {
                ctx.renderer.destroy_layer(menu.layer)?;
                ctx.renderer.unload_image(menu.picture)
            }
            Screen::Playing(level, music) => {
                level.release(ctx)?;
                ctx.audio.unload_sound(*music)
            }
        }
    }
}

fn start_level(ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<Screen> {
    let level = Level::new(ctx, font)?;
    let music = ctx.assets.load_audio("assets/music/adventure.ogg");

    if let Err(error) = ctx
        .audio
        .play(music, PlayParams::default().looped().volume(0.3))
    {
        engine::log::warn!("Could not start the level music: {error}");
    }

    Ok(Screen::Playing(level, music))
}
// ANCHOR_END: screens

// ANCHOR: menu-touch
fn menu(ctx: &mut FrameContext<'_>, font: Font, heading: &str) -> anyhow::Result<Screen> {
    let layer = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
    label(ctx, font, layer, heading, vec2(320.0, 12.0), 38)?;

    let goal = format!("Collect {} coins in {} seconds", COINS.len(), LIMIT);
    label(ctx, font, layer, &goal, vec2(320.0, 108.0), 30)?;
    label(ctx, font, layer, "Tap here to play", vec2(320.0, 160.0), 38)?;
    label(
        ctx,
        font,
        layer,
        "or press Enter or Start",
        vec2(320.0, 206.0),
        25,
    )?;
    label(
        ctx,
        font,
        layer,
        "Hold either side of the ground to walk",
        vec2(320.0, 264.0),
        24,
    )?;
    label(
        ctx,
        font,
        layer,
        "Arrow keys and controllers work too",
        vec2(320.0, 298.0),
        23,
    )?;

    let picture = ctx.assets.load_image("assets/characters/beige_front.png");
    ctx.renderer.create_sprite(
        SpriteSource::Image(picture),
        SpriteInit::new(layer).position(vec2(24.0, 120.0)),
    )?;
    Ok(Screen::Menu(Menu { layer, picture }))
}
// ANCHOR_END: menu-touch

// ANCHOR: touch-controls
fn start_pressed(ctx: &FrameContext<'_>) -> bool {
    if ctx.input.players().p1().start().pressed() {
        return true;
    }

    let pointer = ctx.input.pointer();
    if pointer.primary().pressed() {
        if let Some(position) = pointer.position() {
            return (140.0..240.0).contains(&position.y);
        }
    }
    false
}

fn back_pressed(ctx: &FrameContext<'_>) -> bool {
    if ctx.input.system().back().pressed() || ctx.input.players().p1().b().pressed() {
        return true;
    }

    let pointer = ctx.input.pointer();
    if pointer.primary().pressed() {
        if let Some(position) = pointer.position() {
            return position.x >= 504.0 && position.y < 60.0;
        }
    }
    false
}
// ANCHOR_END: touch-controls

// ANCHOR: record
const BEST_KEY: &str = "best-time";

fn read_time(bytes: &[u8]) -> Option<u32> {
    let bytes: [u8; 4] = bytes.try_into().ok()?;
    let time = u32::from_le_bytes(bytes);
    if time > 0 && time <= (LIMIT * 10.0) as u32 {
        Some(time)
    } else {
        None
    }
}

fn save_time(storage: &mut Storage, time: u32) -> Result<(), StorageError> {
    if let Some(old) = storage
        .get(BEST_KEY)
        .filter(|bytes| read_time(bytes).is_none())
    {
        storage.set("backup-best-time", old.to_vec())?;
    }
    storage.set(BEST_KEY, time.to_le_bytes())
}

fn faster(best: Option<u32>, time: u32) -> bool {
    match best {
        Some(previous) => time < previous,
        None => true,
    }
}

struct Record {
    best: Option<u32>,
    writable: bool,
    request: Option<StorageFlush>,
    message: &'static str,
}

impl Record {
    fn load(storage: &Storage) -> Self {
        let bytes = storage.get(BEST_KEY);
        let best = bytes.and_then(read_time);
        let writable =
            storage.is_enabled() && !matches!(storage.status(), StorageStatus::Failed(_));
        if bytes.is_some() && best.is_none() {
            engine::log::warn!("Unreadable best time. Starting without a record.");
        }

        Self {
            best,
            writable,
            request: None,
            message: if writable { "" } else { "Session only" },
        }
    }

    fn finish(&mut self, storage: &mut Storage, run: Run) {
        if !run.won() || !faster(self.best, run.tenths()) {
            return;
        }

        let time = run.tenths();
        self.best = Some(time);

        if !self.writable {
            return;
        }

        match save_time(storage, time) {
            Ok(()) => {
                self.request = Some(storage.flush());
                self.message = "Saving...";
            }
            Err(error) => {
                engine::log::warn!("Could not save the best time: {error}");
                self.request = None;
                self.message = "Session only";
            }
        }
    }

    fn poll(&mut self, storage: &Storage) -> bool {
        let Some(request) = self.request else {
            return false;
        };

        let previous = self.message;
        match storage.flush_status(request) {
            StorageFlushStatus::Saving => self.message = "Saving...",
            StorageFlushStatus::Saved => {
                self.request = None;
                self.message = "Saved";
            }
            StorageFlushStatus::Failed => self.message = "Save failed",
        }
        self.message != previous
    }

    fn text(&self) -> String {
        let best = match self.best {
            Some(time) => time_text(time),
            None => String::from("--"),
        };
        format!("Best {best}    {}", self.message)
    }
}
// ANCHOR_END: record

// ANCHOR: course-timed
pub struct Course {
    font: Font,
    ping: Sound,
    screen: Screen,
    record: Record,
    record_text: ItemId,
}
// ANCHOR_END: course-timed

// ANCHOR: screens-timed
impl Course {
    fn show_menu(&mut self, ctx: &mut FrameContext<'_>, heading: &str) -> anyhow::Result<()> {
        self.screen.release(ctx)?;
        self.screen = menu(ctx, self.font, heading)?;
        Ok(())
    }

    fn play(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.clear_saved(ctx)?;
        self.screen.release(ctx)?;
        self.screen = start_level(ctx, self.font)?;
        Ok(())
    }

    fn clear_saved(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.record.message == "Saved" {
            self.record.message = "";
            self.show_record(ctx)?;
        }
        Ok(())
    }

    fn show_record(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.update_text(
            self.record_text,
            TextMutation::new().text(self.record.text()),
        )
    }

    fn result(&mut self, ctx: &mut FrameContext<'_>, run: Run) -> anyhow::Result<()> {
        self.clear_saved(ctx)?;
        let heading = if run.won() {
            let new_best = faster(self.record.best, run.tenths());
            self.record.finish(ctx.storage, run);
            self.show_record(ctx)?;
            let words = if new_best { "New best!" } else { "Finished in" };
            format!("{words} {}", time_text(run.tenths()))
        } else {
            format!("Time up!  {}/{} coins", run.taken, COINS.len())
        };

        self.show_menu(ctx, &heading)
    }
}
// ANCHOR_END: screens-timed

impl Game for Course {
    // ANCHOR: config-save
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            input: InputConfig::default().with_keyboard(KEYS),
            storage_id: StorageId::new("org.example.collect-coins"),
            ..GameConfig::default()
        }
    }
    // ANCHOR_END: config-save

    // ANCHOR: new-timed
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        let font = ctx.assets.load_ttf(FONT);
        let ping = ctx.assets.load_audio(PING);
        let screen = menu(ctx, font, "Collect the coins")?;

        let record = Record::load(ctx.storage);
        let overlay = ctx.renderer.create_layer(LayerConfig { priority: 110 })?;
        let record_text = label(ctx, font, overlay, &record.text(), vec2(320.0, 68.0), 25)?;

        Ok(Self {
            font,
            ping,
            screen,
            record,
            record_text,
        })
    }
    // ANCHOR_END: new-timed

    // ANCHOR: frame-timed
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.record.poll(ctx.storage) {
            self.show_record(ctx)?;
        }

        if !font_ready(ctx, self.font)? || !ctx.focused {
            return Ok(());
        }

        if back_pressed(ctx) {
            return self.show_menu(ctx, "Collect the coins");
        }

        match &mut self.screen {
            Screen::Menu(_) => {
                if start_pressed(ctx) {
                    self.play(ctx)?;
                }
            }
            Screen::Playing(level, _) => {
                level.update(ctx, self.font, self.ping)?;
                let run = level.run;
                if run.won() || run.lost() {
                    self.result(ctx, run)?;
                }
            }
        }
        Ok(())
    }
    // ANCHOR_END: frame-timed
}

engine::run!(Course);
// ANCHOR_END: game

#[cfg(test)]
mod tests;
