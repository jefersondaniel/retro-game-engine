//! Inspect a player file in the Quick Start library or a desktop example.
//! The host supplies storage and input. The game owns one scan at a time.

// ANCHOR: pack-scan
use engine::prelude::*;

const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::Start),
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::A),
];

#[derive(Default)]
pub struct Course {
    revision: u64,
    refresh: bool,
    listing: Option<Handle<AssetListing>>,
    header: Option<BinaryAsset>,
}

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Check a pack",
            storage_id: StorageId::new("org.example.pack-check"),
            input: InputConfig::default().with_keyboard(KEYS),
            ..GameConfig::default()
        }
    }

    fn new(_: &mut FrameContext<'_>) -> engine::Result<Self> {
        Ok(Self {
            refresh: true,
            ..Self::default()
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        let player = ctx.input.players().p1();
        if cfg!(target_arch = "wasm32") && player.a().pressed() {
            ctx.host_effects.push(engine::HostEffect::ImportUserContent(
                engine::UserContentImport::Files,
            ));
            engine::log::info!("Click the game to choose files");
        }
        let revision = ctx.assets.user_content_revision();
        if player.start().pressed() || revision != self.revision {
            self.revision = revision;
            self.refresh = true;
        }

        // Finish the old scan before asking for the same bytes again.
        if let Some(handle) = self.header {
            if inspect(ctx, handle)? {
                self.header = None;
            }
            return Ok(());
        }
        if self.refresh && self.listing.is_none() {
            self.refresh = false;
            self.listing = Some(ctx.assets.list("user://"));
        }
        let Some(handle) = self.listing else {
            return Ok(());
        };
        let found = match ctx.assets.readiness(handle)? {
            AssetReadiness::Loading => return Ok(()),
            AssetReadiness::Ready(entries) => {
                for file in entries.files() {
                    engine::log::info!("{} ({} bytes)", file.name, file.size);
                }
                entries.files().any(|file| file.name == "hill.pak")
            }
            AssetReadiness::Failed(error) => {
                engine::log::warn!("Cannot list player files: {error:#}");
                ctx.assets.unload(handle)?;
                self.listing = None;
                return Ok(());
            }
        };
        ctx.assets.unload(handle)?;
        self.listing = None;
        if found {
            self.header = Some(ctx.assets.load_binary_range("user://hill.pak", 0..4));
        } else {
            engine::log::info!("No hill.pak here");
        }
        Ok(())
    }
}

// ANCHOR: pack-header
fn inspect(ctx: &mut FrameContext<'_>, handle: BinaryAsset) -> engine::Result<bool> {
    match ctx.assets.binary_status(handle)? {
        ResourceStatus::Loading | ResourceStatus::Installing => return Ok(false),
        ResourceStatus::Stale => anyhow::bail!("Stale pack handle"),
        ResourceStatus::Failed => {
            let error = ctx.assets.binary_error(handle)?;
            engine::log::warn!("Cannot read hill.pak: {error:?}");
        }
        ResourceStatus::Ready => match ctx.assets.take_binary_range(handle) {
            Ok(read) => engine::log::info!("{}", check_header(&read)),
            Err(error) => engine::log::warn!("Cannot take header: {error:#}"),
        },
    }
    ctx.assets.unload_binary(handle)?;
    Ok(true)
}

fn check_header(read: &BinaryRange) -> &'static str {
    match read.get(0..4) {
        Some(b"HILL") => "Header matches",
        Some(bytes) if bytes.len() == 4 => "Unknown header",
        _ => "Incomplete header",
    }
}
// ANCHOR_END: pack-header

engine::run!(Course);
// ANCHOR_END: pack-scan

#[test]
fn header_handles_short_wrong_and_extra_bytes() -> engine::Result<()> {
    for (file, expected) in [
        (&b"HI"[..], "Incomplete header"),
        (b"hill", "Unknown header"),
        (b"HILLmore", "Header matches"),
    ] {
        let part = BinaryRange::from_slice("hill.pak", file, 0..4)?;
        assert_eq!(check_header(&part), expected);
        assert_eq!(
            check_header(&BinaryRange::whole_file(file.to_vec())),
            expected
        );
    }
    Ok(())
}
