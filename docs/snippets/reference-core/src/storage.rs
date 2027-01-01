//! Checked reference examples for persistent game storage.
//!
//! Values are bytes; these examples encode small numbers and text directly.
//! Games with larger state usually encode it with their own format.

use engine::prelude::*;

// ANCHOR: storage-config
pub struct SavingGame {
    pub high_score: u32,
}

impl Game for SavingGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Space Dodge",
            // Choose once and never change it: a new id starts with empty storage.
            storage_id: StorageId::new("com.example.space-dodge"),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        if let StorageStatus::Failed(reason) = ctx.storage.status() {
            anyhow::bail!("could not load saved scores: {reason}");
        }
        let high_score = match ctx.storage.get("high_score") {
            None => 0,
            Some(bytes) => match bytes.try_into() {
                Ok(score) => u32::from_le_bytes(score),
                Err(_) => {
                    engine::log::warn!("Unreadable high score. Starting at zero.");
                    0
                }
            },
        };
        Ok(Self { high_score })
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}
// ANCHOR_END: storage-config

// ANCHOR: storage-save
pub fn save_high_score(storage: &mut Storage, score: u32) -> Result<StorageFlush, StorageError> {
    if let Some(old) = storage.get("high_score").filter(|bytes| bytes.len() != 4) {
        storage.set("backup-high_score", old.to_vec())?;
    }
    storage.set("high_score", score.to_le_bytes())?;
    // Keep the returned request and check flush_status on later frames.
    Ok(storage.flush())
}
// ANCHOR_END: storage-save

// ANCHOR: storage-status
pub fn save_indicator(storage: &Storage) -> &'static str {
    match storage.status() {
        StorageStatus::Saved => "",
        StorageStatus::Saving => "Saving...",
        StorageStatus::Failed(_) => "Progress could not be saved",
    }
}
// ANCHOR_END: storage-status

// ANCHOR: storage-flush-status
/// A settings screen's Save: the message follows this save alone, so an
/// older failure that a later write fixes doesn't show here.
pub struct SaveMessage {
    pub flush: Option<StorageFlush>,
}

impl SaveMessage {
    pub fn save(&mut self, storage: &mut Storage, settings: &[u8]) {
        self.flush = match storage.set("settings", settings) {
            Ok(()) => Some(storage.flush()),
            // Nothing was kept: no request to wait for.
            Err(_) => None,
        };
    }

    pub fn text(&self, storage: &Storage) -> &'static str {
        let Some(flush) = self.flush else {
            return "Settings not saved";
        };
        match storage.flush_status(flush) {
            StorageFlushStatus::Saving => "Saving...",
            StorageFlushStatus::Saved => "Settings saved",
            StorageFlushStatus::Failed => "Settings not saved",
        }
    }
}
// ANCHOR_END: storage-flush-status

// ANCHOR: storage-id
pub const STORAGE_ID: StorageId = StorageId::new("com.example.space-dodge");
// ANCHOR_END: storage-id

// ANCHOR: storage-limits
pub fn storage_limits() -> (usize, usize, usize) {
    (
        engine::MAX_STORAGE_KEY_LEN,
        engine::MAX_STORAGE_VALUE_BYTES,
        engine::MAX_STORAGE_TOTAL_BYTES,
    )
}
// ANCHOR_END: storage-limits

// ANCHOR: storage-backend
pub struct DemoGame;

impl Game for DemoGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Kiosk Demo",
            storage_id: StorageId::new("com.example.kiosk-demo"),
            ..GameConfig::default()
        }
    }

    // A kiosk build keeps progress only until the game closes.
    fn storage() -> Option<Box<dyn StorageBackend>> {
        Some(Box::new(engine::MemoryStorage::new()))
    }

    fn new(_ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}
// ANCHOR_END: storage-backend
