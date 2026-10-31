//! Private native desktop audio smoke executable.
//!
//! It generates a short PCM tone, plays it through the native backend, waits
//! for the cpal callback to drain non-zero samples, and reports when the current
//! machine has no usable output device instead of claiming real-device success.

#[cfg(feature = "smoke")]
fn main() -> anyhow::Result<()> {
    match engine_native::smoke::run_audio_probe(engine_native::smoke::AudioSmokeOptions::default())?
    {
        engine_native::smoke::AudioSmokeOutcome::Device(report) => {
            println!(
                "native audio smoke observed callback output after {} fills: callbacks={}, drained_samples={}, non_zero_samples={}, underrun_samples={}, dropped_samples={}, stream_errors={}, queued_samples={}, routes={{generated_pcm:{}, resident_wav:{}, encoded_ogg:{}, streamed_mp3:{}}}",
                report.fills,
                report.diagnostics.callbacks,
                report.diagnostics.drained_samples,
                report.diagnostics.non_zero_samples,
                report.diagnostics.underrun_samples,
                report.diagnostics.dropped_samples,
                report.diagnostics.stream_errors,
                report.diagnostics.queued_samples_after_push,
                report.routes.generated_pcm,
                report.routes.resident_wav,
                report.routes.encoded_ogg,
                report.routes.streamed_mp3
            );
        }
        engine_native::smoke::AudioSmokeOutcome::Unavailable { reason } => {
            println!("native audio smoke real-device output not available: {reason}");
        }
    }
    Ok(())
}

#[cfg(not(feature = "smoke"))]
fn main() {
    eprintln!("enable the engine-native smoke feature to run this example");
}
