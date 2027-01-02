+++
title = "Keep old saves working"
weight = 35
+++

A player has 300 points from an older build. Your new game can award
more than 65,535 points, the largest number the old two bytes can
hold. Read the old record, let the player beat it, then reopen the
new record. Keep the old bytes intact throughout.

Start with [Save a high score](@/concepts/saving-data.md). Keep the
same storage ID across builds. The example uses only Rust's integer
conversions and the engine prelude.

## Write Down What The Bytes Mean

A format is an agreement between the build that wrote a value and
every build that might open it. Keep one example from each released
format with your tests. These examples list bytes in decimal.

| Key | Layout | Example | Meaning |
| --- | --- | --- | --- |
| `score-v1` | Two bytes, low byte first | `44 1` | 44 + 256 = 300 |
| `score` | Version 2, then four bytes, low byte first | `2 45 1 0 0` | 45 + 256 = 301 |

The first byte of an old record might itself be 2. A damaged new
record might be exactly two bytes long. Using separate keys removes
both guesses. For later versions under `score`, reserve the first
byte for the version. Give each known version its own reader.

## Read Both, Write One

Replace only `starting_score` in `src/lib.rs` with these two functions.
Keep `decode`, `encode` and `HighScore` from the score page.

<!-- BEGIN COMPILED: score-migrate -->

```rust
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
```
<!-- END COMPILED: score-migrate -->

Read the current key first. If present, its result is final, even
when decoding fails. Falling back silently could turn a newer player's
record into an older one and allow a lower score to overwrite it.
When only the old key exists, widen its number in memory. Every
unsigned two-byte value fits the new game's limit.

There is no write during startup. If the player ties 300 and quits,
the next launch reads the old key again. At 301, `finish` writes
the new key. Keep polling until confirmation. If the process stops
before confirmation, reopen the store to find out which value survived.

This policy assumes players move forward through builds. An older
build can still change `score-v1` after migration. The newer reader
will ignore that change once `score` exists. If both builds must
remain playable, decide how to combine records before shipping.
Taking the higher score can work for points. Combining inventory
from two different checkpoints can give a player the same item twice.

## Run Recovery Tests

Place these tests beside the two functions. Run `cargo test --lib`
from the game folder. The first test starts from known old bytes.
Generating those bytes with today's writer would let a matching
mistake in the writer and reader pass unnoticed.

<!-- BEGIN COMPILED: score-tests -->

```rust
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
```
<!-- END COMPILED: score-tests -->

The second test cuts the record at every possible shorter length.
Even with a valid older record, each cut must return `None`. That
is the signal `HighScore::load` uses to protect the store. Restoring
the good bytes must make the record readable again.

A range check catches some mistakes. Changing 301 to 300 can still
produce perfectly valid bytes. Keep an independent copy if losing
a record would matter. For a larger save, check counts before
allocating space, verify level and item names, and check relationships
such as current health staying within maximum health. Decode into
a temporary value and apply it only after every check passes.

## Recover Without Overwriting The Evidence

Use a disposable store for this exercise. Close all copies of the game
and copy the original files or browser values somewhere safe before
editing. On a file host each key has a `.bin` extension. In browser
storage use byte arrays under the key names, without that extension.

1. Start with only `score-v1` containing the two bytes from the table.
   Check for 300. Earn 301, wait for **Saved**, close and reopen.
   Compare both keys with the table.
2. Copy the new value aside. Shorten it to `2 45`. Reopen and earn
   more points. Look for **Session only** and check that neither
   stored value changes. A successful host read can still return
   bytes the game cannot interpret.
3. Close the game, restore the five bytes and reopen. Check for 301.
   If you only have the old copy, move the damaged current value
   out of the store with the player's agreement. Reopening should
   recover 300. Explain the lost point before offering this choice.

If startup itself reports `Failed`, first resolve the
[storage problem](@/reference/storage-limits.md) and restart.
A missing key during a partial load proves nothing about the original.
For an unknown version, try the build that wrote it before offering
a reset. Saving a backup and replacing the original in two `set` calls
does not guarantee both writes will finish together.

For a checkpoint with changing objects, decide
[which parts of a moment to keep](@/advanced/state-snapshots.md)
before choosing their byte layout.
