//! OpenSL ES device stream for Android apps (ADR 0031).
//!
//! cpal's Android backend links AAudio, which exists only from API 26, so an
//! app built with it cannot load on Android 5 to 7 devices.
//! OpenSL ES ships on every Android version the engine supports, and
//! `libOpenSLES.so` is linked directly through the minimal declarations below
//! (no crate).
//!
//! The stream is an audio player fed by an Android simple buffer queue of
//! `BUFFERS` 16-bit PCM buffers of `BUFFER_MS` each. OpenSL ES calls
//! `on_buffer_played` on its own thread whenever a buffer finishes; the
//! callback refills that buffer from the ring (`write_output`) and enqueues
//! it again, so the device always holds `BUFFERS` buffers.
//!
//! Ownership: `Objects` owns the OpenSL ES objects and the `Callback` whose
//! address is the queue's callback context. It holds the callback as a raw
//! pointer (not a moved `Box`, which would claim unique access while the audio
//! thread uses it) and frees it only after destroying the player, then output
//! mix, then engine; destroying the player stops its callbacks, so the
//! callback never sees freed memory, on success or on a failed `open`.

#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::c_void;
use std::ptr;
use std::sync::Arc;

use engine_core::AudioConfig as MixFormat;

use super::output::{
    audio_startup_error, output_ring, record_stream_error, write_output, FrameLayout,
    NativeAudioDiagnosticsAtomics, OpenedStream,
};

/// Buffers queued on the device, and the length of each.
const BUFFERS: usize = 4;
const BUFFER_MS: u32 = 10;

pub(super) struct DeviceStream {
    // Held only to be destroyed, with the callback, on drop.
    _objects: Objects,
    play: SLPlayItf,
}

impl DeviceStream {
    /// Opens the stream, always in the requested format: an OpenSL ES player
    /// takes PCM at any rate, and Android converts it to the device's.
    pub(super) fn open(
        mix_format: MixFormat,
        diagnostics: &Arc<NativeAudioDiagnosticsAtomics>,
    ) -> anyhow::Result<OpenedStream<Self>> {
        let channel_mask = match mix_format.channels {
            1 => SL_SPEAKER_FRONT_CENTER,
            2 => SL_SPEAKER_FRONT_LEFT | SL_SPEAKER_FRONT_RIGHT,
            channels => {
                return Err(audio_startup_error(
                    "select requested output format",
                    Some("OpenSL ES"),
                    format!("requested {channels} channel(s); OpenSL ES output supports 1 or 2"),
                ))
            }
        };
        let fail = |action: &str, result: SLresult| {
            audio_startup_error(action, Some("OpenSL ES"), format!("error {result}"))
        };
        let frames = (mix_format.sample_rate * BUFFER_MS / 1000).max(1) as usize;
        let samples = frames * mix_format.channels as usize;
        let (producer, consumer) = output_ring(mix_format)?;
        let mut objects = Objects::default();
        // SAFETY: every call below follows the OpenSL ES 1.0.1 contract: an
        // object is realized before its interfaces are fetched, and every
        // pointer handed over outlives the call (or, for the callback
        // context, the player). Failures leave `objects` holding what was
        // created, which its `Drop` destroys.
        unsafe {
            check(
                slCreateEngine(
                    &mut objects.engine,
                    0,
                    ptr::null(),
                    0,
                    ptr::null(),
                    ptr::null(),
                ),
                |result| fail("create the OpenSL ES engine", result),
            )?;
            check(realize(objects.engine), |result| {
                fail("realize the OpenSL ES engine", result)
            })?;
            let engine: SLEngineItf = interface(objects.engine, SL_IID_ENGINE)
                .map_err(|result| fail("get the OpenSL ES engine interface", result))?;

            check(
                ((**engine).CreateOutputMix)(engine, &mut objects.mix, 0, ptr::null(), ptr::null()),
                |result| fail("create the output mix", result),
            )?;
            check(realize(objects.mix), |result| {
                fail("realize the output mix", result)
            })?;

            let mut queue_locator = SLDataLocator_AndroidSimpleBufferQueue {
                locatorType: SL_DATALOCATOR_ANDROIDSIMPLEBUFFERQUEUE,
                numBuffers: BUFFERS as u32,
            };
            let mut format = SLDataFormat_PCM {
                formatType: SL_DATAFORMAT_PCM,
                numChannels: u32::from(mix_format.channels),
                // Milliherz.
                samplesPerSec: mix_format.sample_rate * 1000,
                bitsPerSample: SL_PCMSAMPLEFORMAT_FIXED_16,
                containerSize: SL_PCMSAMPLEFORMAT_FIXED_16,
                channelMask: channel_mask,
                endianness: SL_BYTEORDER_LITTLEENDIAN,
            };
            let mut source = SLDataSource {
                pLocator: (&mut queue_locator as *mut SLDataLocator_AndroidSimpleBufferQueue)
                    .cast(),
                pFormat: (&mut format as *mut SLDataFormat_PCM).cast(),
            };
            let mut mix_locator = SLDataLocator_OutputMix {
                locatorType: SL_DATALOCATOR_OUTPUTMIX,
                outputMix: objects.mix,
            };
            let mut sink = SLDataSink {
                pLocator: (&mut mix_locator as *mut SLDataLocator_OutputMix).cast(),
                pFormat: ptr::null_mut(),
            };
            let ids = [SL_IID_ANDROIDSIMPLEBUFFERQUEUE];
            let required = [SL_BOOLEAN_TRUE];
            check(
                ((**engine).CreateAudioPlayer)(
                    engine,
                    &mut objects.player,
                    &mut source,
                    &mut sink,
                    ids.len() as u32,
                    ids.as_ptr(),
                    required.as_ptr(),
                ),
                |result| {
                    fail(
                        &format!(
                            "create a {} Hz, {} channel(s) audio player",
                            mix_format.sample_rate, mix_format.channels
                        ),
                        result,
                    )
                },
            )?;
            check(realize(objects.player), |result| {
                fail("realize the audio player", result)
            })?;
            let play: SLPlayItf = interface(objects.player, SL_IID_PLAY)
                .map_err(|result| fail("get the play interface", result))?;
            let queue: SLAndroidSimpleBufferQueueItf =
                interface(objects.player, SL_IID_ANDROIDSIMPLEBUFFERQUEUE)
                    .map_err(|result| fail("get the buffer queue interface", result))?;

            objects.callback = Box::into_raw(Box::new(Callback {
                queue,
                buffers: (0..BUFFERS).map(|_| vec![0; samples]).collect(),
                next: 0,
                layout: FrameLayout::same(mix_format.channels),
                consumer,
                diagnostics: Arc::clone(diagnostics),
            }));
            // Prime the queue before registering the callback, so the audio
            // thread is the only user of `Callback` from then on; each
            // completion refills one buffer.
            for _ in 0..BUFFERS {
                (*objects.callback).refill();
            }
            check(
                ((**queue).RegisterCallback)(queue, on_buffer_played, objects.callback.cast()),
                |result| fail("register the buffer queue callback", result),
            )?;
            check(
                ((**play).SetPlayState)(play, SL_PLAYSTATE_PLAYING),
                |result| fail("start the audio player", result),
            )?;
            Ok(OpenedStream {
                stream: Self {
                    _objects: objects,
                    play,
                },
                mix_format,
                producer,
            })
        }
    }

    pub(super) fn set_paused(&self, paused: bool) -> Result<(), String> {
        let state = if paused {
            SL_PLAYSTATE_PAUSED
        } else {
            SL_PLAYSTATE_PLAYING
        };
        // SAFETY: `play` belongs to the live player in `self._objects`.
        let result = unsafe { ((**self.play).SetPlayState)(self.play, state) };
        if result == SL_RESULT_SUCCESS {
            Ok(())
        } else {
            Err(format!(
                "OpenSL ES SetPlayState({state}) failed with error {result}"
            ))
        }
    }
}

/// State the buffer queue callback owns.
struct Callback {
    queue: SLAndroidSimpleBufferQueueItf,
    buffers: Vec<Vec<i16>>,
    /// The buffer that finishes playing next (the queue is first in, first
    /// out), and so the next to refill.
    next: usize,
    layout: FrameLayout,
    consumer: ringbuf::HeapCons<i16>,
    diagnostics: Arc<NativeAudioDiagnosticsAtomics>,
}

impl Callback {
    fn refill(&mut self) {
        let buffer = &mut self.buffers[self.next];
        write_output(
            buffer,
            self.layout,
            &mut self.consumer,
            &self.diagnostics,
            |sample| sample,
        );
        // SAFETY: the buffer stays allocated, and is not written again, until
        // the queue reports it played.
        let result = unsafe {
            ((**self.queue).Enqueue)(
                self.queue,
                buffer.as_ptr().cast(),
                std::mem::size_of_val(buffer.as_slice()) as u32,
            )
        };
        if result != SL_RESULT_SUCCESS {
            record_stream_error(
                &self.diagnostics,
                format!("OpenSL ES Enqueue failed with error {result}"),
            );
        }
        self.next = (self.next + 1) % self.buffers.len();
    }
}

extern "C" fn on_buffer_played(_queue: SLAndroidSimpleBufferQueueItf, context: *mut c_void) {
    // SAFETY: `context` is the `Callback` registered in `open`, which
    // outlives the player (see the module comment). OpenSL ES calls this from
    // one thread at a time, and nothing else touches the callback meanwhile.
    let callback = unsafe { &mut *context.cast::<Callback>() };
    callback.refill();
}

/// The OpenSL ES objects of a stream, destroyed in reverse order of
/// creation, and the player's callback state, freed last. Null until created.
struct Objects {
    engine: SLObjectItf,
    mix: SLObjectItf,
    player: SLObjectItf,
    callback: *mut Callback,
}

impl Default for Objects {
    fn default() -> Self {
        Self {
            engine: ptr::null(),
            mix: ptr::null(),
            player: ptr::null(),
            callback: ptr::null_mut(),
        }
    }
}

impl Drop for Objects {
    fn drop(&mut self) {
        for object in [self.player, self.mix, self.engine] {
            if !object.is_null() {
                // SAFETY: each object was created by this stream and is
                // destroyed once; Destroy also stops a player's callbacks.
                unsafe { ((**object).Destroy)(object) };
            }
        }
        if !self.callback.is_null() {
            // SAFETY: created by `Box::into_raw` in `open`; the player that
            // called into it is destroyed above.
            drop(unsafe { Box::from_raw(self.callback) });
        }
    }
}

unsafe fn realize(object: SLObjectItf) -> SLresult {
    ((**object).Realize)(object, SL_BOOLEAN_FALSE)
}

unsafe fn interface<T>(object: SLObjectItf, id: SLInterfaceID) -> Result<*const T, SLresult> {
    let mut interface: *const T = ptr::null();
    let result = ((**object).GetInterface)(object, id, (&mut interface as *mut *const T).cast());
    if result == SL_RESULT_SUCCESS && !interface.is_null() {
        Ok(interface)
    } else {
        Err(result)
    }
}

fn check(result: SLresult, error: impl FnOnce(SLresult) -> anyhow::Error) -> anyhow::Result<()> {
    if result == SL_RESULT_SUCCESS {
        Ok(())
    } else {
        Err(error(result))
    }
}

// --- OpenSL ES 1.0.1 and Android extension declarations (SLES/OpenSLES.h,
// SLES/OpenSLES_Android.h). Interfaces are pointers to pointers to tables of
// function pointers; only the entries used here are typed, the earlier ones
// are kept as placeholders so later offsets match the C layout.

type SLresult = u32;
type SLboolean = u32;
type SLuint32 = u32;

const SL_RESULT_SUCCESS: SLresult = 0;
const SL_BOOLEAN_FALSE: SLboolean = 0;
const SL_BOOLEAN_TRUE: SLboolean = 1;
const SL_DATALOCATOR_OUTPUTMIX: SLuint32 = 0x0000_0004;
const SL_DATALOCATOR_ANDROIDSIMPLEBUFFERQUEUE: SLuint32 = 0x8000_07BD;
const SL_DATAFORMAT_PCM: SLuint32 = 0x0000_0002;
const SL_PCMSAMPLEFORMAT_FIXED_16: SLuint32 = 0x0010;
const SL_SPEAKER_FRONT_LEFT: SLuint32 = 0x0000_0001;
const SL_SPEAKER_FRONT_RIGHT: SLuint32 = 0x0000_0002;
const SL_SPEAKER_FRONT_CENTER: SLuint32 = 0x0000_0004;
const SL_BYTEORDER_LITTLEENDIAN: SLuint32 = 0x0000_0002;
const SL_PLAYSTATE_PAUSED: SLuint32 = 0x0000_0002;
const SL_PLAYSTATE_PLAYING: SLuint32 = 0x0000_0003;

#[repr(C)]
struct SLInterfaceID_ {
    _opaque: [u8; 0],
}
type SLInterfaceID = *const SLInterfaceID_;

type Placeholder = *const c_void;

#[repr(C)]
struct SLObjectItf_ {
    Realize: unsafe extern "C" fn(SLObjectItf, SLboolean) -> SLresult,
    Resume: Placeholder,
    GetState: Placeholder,
    GetInterface: unsafe extern "C" fn(SLObjectItf, SLInterfaceID, *mut c_void) -> SLresult,
    RegisterCallback: Placeholder,
    AbortAsyncOperation: Placeholder,
    Destroy: unsafe extern "C" fn(SLObjectItf),
}
type SLObjectItf = *const *const SLObjectItf_;

#[repr(C)]
struct SLEngineItf_ {
    CreateLEDDevice: Placeholder,
    CreateVibraDevice: Placeholder,
    CreateAudioPlayer: unsafe extern "C" fn(
        SLEngineItf,
        *mut SLObjectItf,
        *mut SLDataSource,
        *mut SLDataSink,
        SLuint32,
        *const SLInterfaceID,
        *const SLboolean,
    ) -> SLresult,
    CreateAudioRecorder: Placeholder,
    CreateMidiPlayer: Placeholder,
    CreateListener: Placeholder,
    Create3DGroup: Placeholder,
    CreateOutputMix: unsafe extern "C" fn(
        SLEngineItf,
        *mut SLObjectItf,
        SLuint32,
        *const SLInterfaceID,
        *const SLboolean,
    ) -> SLresult,
}
type SLEngineItf = *const *const SLEngineItf_;

#[repr(C)]
struct SLPlayItf_ {
    SetPlayState: unsafe extern "C" fn(SLPlayItf, SLuint32) -> SLresult,
}
type SLPlayItf = *const *const SLPlayItf_;

#[repr(C)]
struct SLAndroidSimpleBufferQueueItf_ {
    Enqueue:
        unsafe extern "C" fn(SLAndroidSimpleBufferQueueItf, *const c_void, SLuint32) -> SLresult,
    Clear: Placeholder,
    GetState: Placeholder,
    RegisterCallback: unsafe extern "C" fn(
        SLAndroidSimpleBufferQueueItf,
        extern "C" fn(SLAndroidSimpleBufferQueueItf, *mut c_void),
        *mut c_void,
    ) -> SLresult,
}
type SLAndroidSimpleBufferQueueItf = *const *const SLAndroidSimpleBufferQueueItf_;

#[repr(C)]
struct SLDataLocator_AndroidSimpleBufferQueue {
    locatorType: SLuint32,
    numBuffers: SLuint32,
}

#[repr(C)]
struct SLDataFormat_PCM {
    formatType: SLuint32,
    numChannels: SLuint32,
    samplesPerSec: SLuint32,
    bitsPerSample: SLuint32,
    containerSize: SLuint32,
    channelMask: SLuint32,
    endianness: SLuint32,
}

#[repr(C)]
struct SLDataLocator_OutputMix {
    locatorType: SLuint32,
    outputMix: SLObjectItf,
}

#[repr(C)]
struct SLDataSource {
    pLocator: *mut c_void,
    pFormat: *mut c_void,
}

#[repr(C)]
struct SLDataSink {
    pLocator: *mut c_void,
    pFormat: *mut c_void,
}

#[link(name = "OpenSLES")]
extern "C" {
    static SL_IID_ENGINE: SLInterfaceID;
    static SL_IID_PLAY: SLInterfaceID;
    static SL_IID_ANDROIDSIMPLEBUFFERQUEUE: SLInterfaceID;

    fn slCreateEngine(
        engine: *mut SLObjectItf,
        num_options: SLuint32,
        options: *const c_void,
        num_interfaces: SLuint32,
        interface_ids: *const SLInterfaceID,
        interface_required: *const SLboolean,
    ) -> SLresult;
}
