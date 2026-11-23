//! A sound's bytes as a seekable `symphonia` source, shared or owned, never
//! copied, that may hide its length.
//!
//! The streamed passes read the file the sound shares (`Arc<[u8]>`); the
//! resident decode reads the payload it was handed (`Vec<u8>`). Hiding the
//! length changes what the readers do with it:
//!
//! - The MPEG audio reader, given the length and no Xing, Info or VBRI
//!   header, estimates the number of frames from the average size of the
//!   first 16 and trims every packet after the estimate: it cut the ending of
//!   any untagged MP3 whose opening frames are larger than its average (20 of
//!   36 frames of a VBR excerpt). MP3 is always read without the length, so
//!   it ends with its last whole frame, as FFmpeg decodes it, and a header
//!   that states the length still trims it.
//! - The Ogg reader, given the length, looks for the last page in the final
//!   65,307 bytes while opening and fails to open when it finds none (a long
//!   text after the last page). Without the length it opens, the stream's
//!   length is unknown and the engine does not seek in it.
//!
//! Accurate seeks need only a source that seeks.

use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::sync::Arc;

use symphonia::core::io::MediaSource;

/// The bytes behind a source: a streamed sound's shared file or a resident
/// sound's payload.
#[derive(Clone)]
enum Bytes {
    Shared(Arc<[u8]>),
    Owned(Arc<Vec<u8>>),
}

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        match self {
            Self::Shared(bytes) => bytes,
            Self::Owned(bytes) => bytes,
        }
    }
}

/// A sound's bytes from `start` on, as a seekable source.
#[derive(Clone)]
pub(in crate::audio) struct AudioBytes {
    bytes: Bytes,
    start: usize,
    /// Where the next read starts, from `start`.
    position: u64,
    /// Whether `byte_len` reports the length.
    reports_length: bool,
}

impl AudioBytes {
    /// A shared file from `start` on (after the tags the caller skips).
    pub(in crate::audio) fn shared(bytes: Arc<[u8]>, start: usize) -> Self {
        Self::new(Bytes::Shared(bytes), start)
    }

    /// A payload the decode owns.
    pub(in crate::audio) fn owned(bytes: Vec<u8>) -> Self {
        Self::new(Bytes::Owned(Arc::new(bytes)), 0)
    }

    fn new(bytes: Bytes, start: usize) -> Self {
        Self {
            bytes,
            start,
            position: 0,
            reports_length: false,
        }
    }

    /// The same bytes, reporting their length to the reader.
    pub(in crate::audio) fn reporting_length(mut self) -> Self {
        self.reports_length = true;
        self
    }

    fn audio(&self) -> &[u8] {
        &self.bytes.as_ref()[self.start..]
    }
}

impl Read for AudioBytes {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let audio = self.audio();
        let at = (self.position as usize).min(audio.len());
        let count = buffer.len().min(audio.len() - at);
        buffer[..count].copy_from_slice(&audio[at..at + count]);
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for AudioBytes {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let length = self.audio().len() as i64;
        let position = match to {
            SeekFrom::Start(offset) => offset as i64,
            SeekFrom::End(offset) => length + offset,
            SeekFrom::Current(offset) => self.position as i64 + offset,
        };
        if position < 0 {
            return Err(std::io::Error::new(
                ErrorKind::InvalidInput,
                "seek before the start of the audio",
            ));
        }
        self.position = position as u64;
        Ok(self.position)
    }
}

impl MediaSource for AudioBytes {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        self.reports_length.then(|| self.audio().len() as u64)
    }
}
