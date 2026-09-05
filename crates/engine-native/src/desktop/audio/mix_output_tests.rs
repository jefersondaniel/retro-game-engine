//! Fake-output integration checks for wide accumulation and chunked fills.
//!
//! Exercise the backend-owned reusable scratch across multiple chunks without
//! opening an OS device; transport worker tests remain in `stream/tests`.

use super::*;
use crate::allocation_counter::count_allocations;
use ringbuf::traits::Consumer;

#[test]
fn oversized_fill_preserves_stereo_continuity_without_scratch_growth() -> anyhow::Result<()> {
    let config = AudioConfig {
        sample_rate: 100,
        channels: 2,
    };
    let (mut backend, mut consumer) = NativeAudioBackend::new_for_test(config, 2048);
    let samples: Vec<i16> = (0..7)
        .flat_map(|frame| [10 + frame * 100, -10 - frame * 100])
        .collect();
    let BackendInstall::Ready(sound) = backend.install_sound(
        1,
        &SoundPayload::Pcm(DecodedPcm::new(100, 2, samples.clone())?),
    )?
    else {
        panic!("PCM should install immediately");
    };
    backend.play(sound, &PlayParams::default().looped())?;

    // Advance by three source frames before the measured multi-chunk call.
    let mut warm = [0; 6];
    backend.fill(&mut warm);
    let mut drained_warm = [0; 6];
    assert_eq!(consumer.pop_slice(&mut drained_warm), warm.len());
    assert_eq!(drained_warm, warm);

    let capacity = backend.mix_scratch.capacity();
    let scratch_len = backend.mix_scratch.len();
    let mut output = vec![0; scratch_len * 3 + 8];
    let allocations = count_allocations(|| backend.fill(&mut output));
    assert_eq!(allocations, 0);
    assert_eq!(backend.mix_scratch.capacity(), capacity);
    assert_eq!(backend.mix_scratch.len(), scratch_len);
    for (index, sample) in output.iter().enumerate() {
        assert_eq!(
            *sample,
            samples[(index + warm.len()) % samples.len()],
            "sample {index}"
        );
    }
    let mut drained = vec![0; output.len()];
    assert_eq!(consumer.pop_slice(&mut drained), output.len());
    assert_eq!(drained, output);
    Ok(())
}
