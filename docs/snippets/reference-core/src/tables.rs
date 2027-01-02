//! Build a room from a level file. Only tests use desktop file access.
//! The game asks Assets for a listing and then the first level.

// ANCHOR: data-0
use engine::prelude::*;

#[derive(Debug, PartialEq)]
struct Room {
    player: (usize, usize),
    enemies: Vec<(usize, usize)>,
    walls: Vec<(usize, usize)>,
}

fn build_room(path: &str, bytes: &[u8]) -> engine::Result<Room> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| anyhow::anyhow!("{path}: invalid UTF-8 at byte {}", e.valid_up_to() + 1))?;
    let mut rows = text.lines();
    let mut player = None;
    let mut enemies = Vec::new();
    let mut walls = Vec::new();
    for y in 0..2 {
        let row = y + 1;
        let line = rows
            .next()
            .ok_or_else(|| anyhow::anyhow!("{path}: missing row {row}"))?;
        let width = line.chars().count();
        anyhow::ensure!(
            width == 4,
            "{path}: row {row}: expected 4 cells, got {width}"
        );
        for (x, cell) in line.chars().enumerate() {
            let col = x + 1;
            match cell {
                '.' => {}
                '#' => walls.push((x, y)),
                'E' => enemies.push((x, y)),
                'P' if player.is_none() => player = Some((x, y)),
                'P' => anyhow::bail!("{path}: row {row}, column {col}: second player"),
                _ => anyhow::bail!("{path}: row {row}, column {col}: unknown cell {cell:?}"),
            }
        }
    }
    anyhow::ensure!(rows.next().is_none(), "{path}: unexpected row 3");
    Ok(Room {
        player: player.ok_or_else(|| anyhow::anyhow!("{path}: missing player"))?,
        enemies,
        walls,
    })
}
// ANCHOR_END: data-0

// ANCHOR: data-1
#[test]
fn check_room() -> engine::Result<()> {
    let path = "content/assets/levels/01.level";
    let room = build_room(path, &std::fs::read(path)?)?;
    assert_eq!(room.player, (0, 0));
    assert_eq!(room.enemies, [(1, 1)]);
    assert_eq!(room.walls, [(2, 0)]);

    for (bytes, problem) in [
        (&b"P...\n..?"[..], "row 2: expected 4 cells, got 3"),
        (b"P...\n..?.", "row 2, column 3: unknown cell '?'"),
        (b"P...\nP...", "row 2, column 1: second player"),
        (b"....\n....", "missing player"),
        (b"P...", "missing row 2"),
        (b"P...\n....\n.", "unexpected row 3"),
        (b"P.\xff.", "invalid UTF-8 at byte 3"),
    ] {
        let error = build_room("bad.level", bytes).unwrap_err();
        assert_eq!(error.to_string(), format!("bad.level: {problem}"));
    }
    Ok(())
}
// ANCHOR_END: data-1

// ANCHOR: level-index
const FOLDER: &str = "assets/levels";

fn first_level(list: &AssetListing) -> engine::Result<String> {
    let entry = list
        .files()
        .find(|file| file.name.ends_with(".level"))
        .ok_or_else(|| anyhow::anyhow!("{FOLDER}: no .level files"))?;
    Ok(format!("{FOLDER}/{}", entry.name))
}

#[test]
fn check_index() -> engine::Result<()> {
    use engine::host::sources::AssetIndex;
    let text = std::fs::read_to_string("content/asset-index.txt")?;
    let index = AssetIndex::parse(&text)?;
    let list = AssetListing::new(index.list(FOLDER, AssetPathCase::Exact)?);
    let path = first_level(&list)?;
    assert_eq!(path, "assets/levels/01.level");
    let bytes = std::fs::read(format!("content/{path}"))?;
    let entry = index.probe(&path, AssetPathCase::Exact)?.unwrap();
    assert_eq!(entry.size, bytes.len() as u64, "Stale size for {path}");
    assert_eq!(build_room(&path, &bytes)?.player, (0, 0));
    Ok(())
}
// ANCHOR_END: level-index

// ANCHOR: level-game
enum Stage {
    Listing(Handle<AssetListing>),
    Reading(String, BinaryAsset),
    Playing(Room),
}

pub struct Course(Stage);

impl Course {
    fn advance(&mut self, assets: &mut Assets) -> engine::Result<()> {
        match &self.0 {
            Stage::Listing(handle) => {
                let choice = match assets.readiness(*handle)? {
                    AssetReadiness::Loading => return Ok(()),
                    AssetReadiness::Failed(e) => anyhow::bail!("Listing {FOLDER}: {e}"),
                    AssetReadiness::Ready(list) => first_level(&list),
                };
                assets.unload(*handle)?;
                let path = choice?;
                let file = assets.load_binary(&path);
                self.0 = Stage::Reading(path, file);
            }
            Stage::Reading(path, handle) => match assets.binary_status(*handle)? {
                ResourceStatus::Loading | ResourceStatus::Installing => {}
                ResourceStatus::Stale => anyhow::bail!("{path}: unloaded too soon"),
                ResourceStatus::Failed => {
                    anyhow::bail!("{path}: {:?}", assets.binary_error(*handle)?)
                }
                ResourceStatus::Ready => {
                    let bytes = assets.take_binary(*handle)?;
                    assets.unload_binary(*handle)?;
                    self.0 = Stage::Playing(build_room(path, &bytes)?);
                }
            },
            Stage::Playing(room) => {
                // Start movement and collision checks here.
                debug_assert!(!room.walls.contains(&room.player));
            }
        }
        Ok(())
    }
}

impl Game for Course {
    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        Ok(Self(Stage::Listing(ctx.assets.list(FOLDER))))
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        self.advance(ctx.assets)
    }
}
// ANCHOR_END: level-game

// ANCHOR: level-queue
#[test]
fn start_level() -> engine::Result<()> {
    use engine::host::{serve_request, sources::DirectorySource, RuntimeBuilder, ServedSources};
    let source = DirectorySource::new("content", AssetPathCase::Exact);
    let mut assets = RuntimeBuilder::new()?.take_assets()?;
    let queue = assets.load_channels().unwrap();
    let mut game = Course(Stage::Listing(assets.list(FOLDER)));
    for path in [FOLDER, "assets/levels/01.level"] {
        game.advance(&mut assets)?;
        let request = queue.requests.try_recv()?;
        assert_eq!(request.path, path);
        let deps = LoadDeps::new(request.path.clone(), assets.dependency_requester());
        let reply = serve_request(&request, ServedSources::content(&source), deps);
        queue.completions.send(reply).unwrap();
        assets.prepare()?;
        game.advance(&mut assets)?;
    }
    let Stage::Playing(room) = game.0 else {
        anyhow::bail!("Room never started")
    };
    assert_eq!(room.enemies, [(1, 1)]);
    Ok(())
}
// ANCHOR_END: level-queue
