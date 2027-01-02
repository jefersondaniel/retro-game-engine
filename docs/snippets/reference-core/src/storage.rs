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

// ANCHOR: score-format
const SCORE: &str = "score";
const MAX_SCORE: u32 = 1_000_000;

fn encode(score: u32) -> [u8; 5] {
    let [a, b, c, d] = score.to_le_bytes();
    [2, a, b, c, d]
}

fn decode(bytes: &[u8]) -> Option<u32> {
    let &[2, a, b, c, d] = bytes else {
        return None;
    };
    let score = u32::from_le_bytes([a, b, c, d]);
    (score <= MAX_SCORE).then_some(score)
}

fn starting_score(storage: &Storage) -> Option<u32> {
    match storage.get(SCORE) {
        Some(bytes) => decode(bytes),
        None => Some(0),
    }
}
// ANCHOR_END: score-format

// ANCHOR: score-state
pub struct HighScore {
    pub best: u32,
    pub message: &'static str,
    writable: bool,
    pending: Option<StorageFlush>,
}

impl HighScore {
    pub fn load(storage: &Storage) -> Self {
        let loaded = starting_score(storage);
        let writable = storage.is_enabled()
            && !matches!(storage.status(), StorageStatus::Failed(_))
            && loaded.is_some();
        Self {
            best: loaded.unwrap_or(0),
            message: if writable { "" } else { "Session only" },
            writable,
            pending: None,
        }
    }

    pub fn finish(&mut self, storage: &mut Storage, score: u32) {
        if score <= self.best || score > MAX_SCORE {
            return;
        }
        self.best = score;
        if !self.writable {
            return;
        }
        match storage.set(SCORE, encode(score)) {
            Ok(()) => {
                self.pending = Some(storage.flush());
                self.message = "Saving...";
            }
            Err(_) => {
                self.pending = None;
                self.message = "Session only";
            }
        }
    }

    pub fn poll(&mut self, storage: &Storage) {
        if let Some(request) = self.pending {
            self.message = match storage.flush_status(request) {
                StorageFlushStatus::Saving => "Saving...",
                StorageFlushStatus::Failed => "Save failed",
                StorageFlushStatus::Saved => {
                    self.pending = None;
                    "Saved"
                }
            };
        }
    }
}
// ANCHOR_END: score-state

pub mod migration {
    use super::*;

    // ANCHOR: score-migrate
    fn read_versions(current: Option<&[u8]>, old: Option<&[u8]>) -> Option<u32> {
        if let Some(bytes) = current {
            return decode(bytes);
        }
        match old {
            Some(bytes) => Some(u32::from(u16::from_le_bytes(bytes.try_into().ok()?))),
            None => Some(0),
        }
    }

    pub fn starting_score(storage: &Storage) -> Option<u32> {
        read_versions(storage.get(SCORE), storage.get("score-v1"))
    }
    // ANCHOR_END: score-migrate

    // ANCHOR: score-tests
    #[test]
    fn upgrade_a_record() {
        let old = [44, 1];
        let score = read_versions(None, Some(&old)).unwrap();
        assert_eq!(score, 300);
        let saved = encode(score + 1);
        assert_eq!(saved, [2, 45, 1, 0, 0]);
        assert_eq!(read_versions(Some(&saved), Some(&old)), Some(301));
        assert_eq!(read_versions(None, None), Some(0));
    }

    #[test]
    fn protect_unreadable_records() {
        let old = [44, 1];
        let good = encode(MAX_SCORE);
        assert_eq!(decode(&good), Some(MAX_SCORE));
        for end in 0..good.len() {
            assert_eq!(read_versions(Some(&good[..end]), Some(&old)), None);
        }
        assert_eq!(decode(&[2, 1, 0, 0, 0, 0]), None);
        assert_eq!(decode(&[3, 1, 0, 0, 0]), None);
        assert_eq!(decode(&encode(MAX_SCORE + 1)), None);
        assert_eq!(read_versions(None, Some(&[44])), None);
        assert_eq!(read_versions(Some(&good), Some(&old)), Some(MAX_SCORE));
    }
    // ANCHOR_END: score-tests
}

// ANCHOR: rewind-history
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub tick: u64,
    pub coins: Vec<u32>,
    pub points: u32,
}

#[derive(Default)]
pub struct History {
    past: std::collections::VecDeque<Moment>,
}

impl History {
    pub fn remember(&mut self, now: &Moment) {
        if self.past.len() == 20 {
            self.past.pop_front();
        }
        self.past.push_back(now.clone());
    }

    pub fn rewind(&mut self, now: &mut Moment) -> bool {
        let Some(earlier) = self.past.pop_back() else {
            return false;
        };
        *now = earlier;
        true
    }
}
// ANCHOR_END: rewind-history

// ANCHOR: rewind-test
#[test]
fn rewind_and_take_a_different_coin() {
    let mut history = History::default();
    let mut now = Moment {
        tick: 0,
        coins: vec![7, 9],
        points: 0,
    };
    history.remember(&now);
    now.coins.remove(0);
    now.points += 1;
    now.tick += 1;
    assert!(history.rewind(&mut now));
    assert_eq!(now.coins, [7, 9]);
    assert_eq!((now.tick, now.points), (0, 0));
    assert!(!history.rewind(&mut now));
    history.remember(&now);
    now.coins.remove(1);
    now.points += 1;
    now.tick += 1;
    assert_eq!(now.coins, [7]);
    assert_eq!((now.tick, now.points), (1, 1));
}
// ANCHOR_END: rewind-test
