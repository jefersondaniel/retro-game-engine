//! Background decoder worker for native desktop audio installs.
//!
//! The `AudioBackend` install path can return `Pending`; this worker keeps OGG
//! and MP3 decoding off the game thread and reports decoded `DecodedPcm` payloads
//! back to the backend through a channel polled during `Audio::prepare`.

use std::io::Cursor;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{Builder as ThreadBuilder, JoinHandle};

use engine_core::DecodedPcm;
use lewton::inside_ogg::OggStreamReader;
#[cfg(test)]
use symphonia::core::audio::GenericAudioBufferRef;
#[cfg(test)]
use symphonia::core::codecs::audio::AudioDecoderOptions;
#[cfg(test)]
use symphonia::core::errors::Error as SymphoniaError;
#[cfg(test)]
use symphonia::core::formats::probe::Hint;
#[cfg(test)]
use symphonia::core::formats::FormatOptions;
#[cfg(test)]
use symphonia::core::formats::TrackType;
#[cfg(test)]
use symphonia::core::io::MediaSourceStream;
#[cfg(test)]
use symphonia::core::meta::MetadataOptions;

use super::super::diagnostics::join_worker_with_warning;

pub(super) struct DecodeWorker {
    pub(super) requests: Sender<DecodeRequest>,
    pub(super) completions: Receiver<DecodeCompletion>,
    handle: Option<JoinHandle<()>>,
}

impl DecodeWorker {
    pub(super) fn start() -> anyhow::Result<Self> {
        let (request_tx, request_rx) = mpsc::channel::<DecodeRequest>();
        let (completion_tx, completion_rx) = mpsc::channel::<DecodeCompletion>();
        let handle = ThreadBuilder::new()
            .name("engine-native-audio-decode-worker".to_owned())
            .spawn(move || {
                while let Ok(request) = request_rx.recv() {
                    let result = match request.payload {
                        DecodePayload::Ogg(bytes) => decode_ogg(bytes),
                    }
                    .map_err(|error| error.to_string());
                    if completion_tx
                        .send(DecodeCompletion {
                            sound_id: request.sound_id,
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|error| {
                anyhow::anyhow!("native audio decode worker failed to start: {error}")
            })?;
        Ok(Self {
            requests: request_tx,
            completions: completion_rx,
            handle: Some(handle),
        })
    }

    #[cfg(test)]
    fn close_completions_for_test(&mut self) {
        let (_replacement_tx, replacement_rx) = mpsc::channel();
        self.completions = replacement_rx;
    }
}

impl Drop for DecodeWorker {
    fn drop(&mut self) {
        let (replacement, _rx) = mpsc::channel();
        let old = std::mem::replace(&mut self.requests, replacement);
        drop(old);
        if let Some(handle) = self.handle.take() {
            join_worker_with_warning(handle);
        }
    }
}

pub(super) struct DecodeRequest {
    pub(super) sound_id: u64,
    pub(super) payload: DecodePayload,
}

pub(super) enum DecodePayload {
    Ogg(Vec<u8>),
}

pub(super) struct DecodeCompletion {
    pub(super) sound_id: u64,
    pub(super) result: Result<DecodedPcm, String>,
}

fn decode_ogg(bytes: Vec<u8>) -> anyhow::Result<DecodedPcm> {
    let mut reader = OggStreamReader::new(Cursor::new(bytes))
        .map_err(|error| anyhow::anyhow!("failed to decode OGG audio: {error}"))?;
    let sample_rate = reader.ident_hdr.audio_sample_rate;
    let channels = reader.ident_hdr.audio_channels as u16;
    let mut samples = Vec::new();
    while let Some(packet) = reader
        .read_dec_packet_itl()
        .map_err(|error| anyhow::anyhow!("failed to read OGG audio packet: {error}"))?
    {
        samples.extend(packet);
    }
    DecodedPcm::new(sample_rate, channels, samples)
}

#[cfg(test)]
fn decode_mp3(bytes: Vec<u8>) -> anyhow::Result<DecodedPcm> {
    let source = Box::new(Cursor::new(bytes));
    let stream = MediaSourceStream::new(source, Default::default());
    let mut hint = Hint::new();
    hint.with_extension("mp3");
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|error| anyhow::anyhow!("failed to probe MP3 audio: {error}"))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| anyhow::anyhow!("MP3 audio has no default audio track"))?;
    let codec_params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or_else(|| anyhow::anyhow!("MP3 audio track has no audio codec parameters"))?;
    let track_id = track.id;
    let sample_rate = codec_params
        .sample_rate
        .ok_or_else(|| anyhow::anyhow!("MP3 audio track has no sample rate"))?;
    let channels = codec_params
        .channels
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("MP3 audio track has no channel layout"))?
        .count() as u16;
    if channels == 0 {
        anyhow::bail!("MP3 audio track has zero channels");
    }
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(codec_params, &AudioDecoderOptions::default())
        .map_err(|error| anyhow::anyhow!("failed to create MP3 decoder: {error}"))?;
    let mut samples = Vec::new();
    loop {
        let Some(packet) = format.next_packet()? else {
            break;
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buffer) => push_symphonia_samples(&mut samples, buffer),
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(SymphoniaError::ResetRequired) => {
                anyhow::bail!("MP3 decoder reset is not supported in native audio")
            }
            Err(error) => return Err(anyhow::anyhow!("failed to decode MP3 packet: {error}")),
        }
    }
    DecodedPcm::new(sample_rate, channels, samples)
}

#[cfg(test)]
fn push_symphonia_samples(samples: &mut Vec<i16>, buffer: GenericAudioBufferRef<'_>) {
    let mut interleaved = vec![0; buffer.samples_interleaved()];
    buffer.copy_to_slice_interleaved(&mut interleaved);
    samples.extend(interleaved);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_committed_ogg_fixture() -> anyhow::Result<()> {
        let bytes = include_bytes!(
            "../../../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg"
        );
        let pcm = decode_ogg(bytes.to_vec())?;

        assert!(pcm.sample_rate > 0);
        assert!(pcm.channels > 0);
        assert!(!pcm.samples.is_empty());
        assert!(pcm.samples.iter().any(|sample| *sample != 0));
        Ok(())
    }

    #[test]
    fn decodes_committed_mp3_fixture() -> anyhow::Result<()> {
        let bytes =
            include_bytes!("../../../../../examples/assets/komiku-poupi-adventures/adventure.mp3");
        let pcm = decode_mp3(bytes.to_vec())?;

        assert!(pcm.sample_rate > 0);
        assert!(pcm.channels > 0);
        assert!(!pcm.samples.is_empty());
        assert!(pcm.samples.iter().any(|sample| *sample != 0));
        Ok(())
    }

    #[test]
    fn decode_worker_stops_when_completion_receiver_disconnects() -> anyhow::Result<()> {
        let mut worker = DecodeWorker::start()?;
        worker.close_completions_for_test();
        worker.requests.send(DecodeRequest {
            sound_id: 7,
            payload: DecodePayload::Ogg(Vec::new()),
        })?;

        for _ in 0..100 {
            if worker
                .handle
                .as_ref()
                .is_some_and(|handle| handle.is_finished())
            {
                assert!(worker
                    .requests
                    .send(DecodeRequest {
                        sound_id: 8,
                        payload: DecodePayload::Ogg(Vec::new()),
                    })
                    .is_err());
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        anyhow::bail!("decode worker did not stop after completion receiver disconnected");
    }
}
