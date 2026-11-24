//! Sound: the engine's mix, written to the kernel's PCM device.
//!
//! The stick's only sound output is HDMI, ALSA card 0 device 0. The program is
//! linked statically, so there is no alsa-lib: this talks to
//! `/dev/snd/pcmC0D0p` with the kernel's own ioctls (`sound/asound.h`), which
//! for playing interleaved 16-bit samples are few: describe the stream
//! (`HW_PARAMS`), `PREPARE`, then `write` samples.
//!
//! The engine mixes on the game thread (ADR 0022). Once a frame, `pump` asks
//! the device how much sound is still queued and mixes enough to bring the
//! queue back to a target of three frames (50 ms, as the desktop host keeps;
//! the H133's HDMI device holds 85 ms at most). A frame that runs long
//! eats into the queue instead of leaving a gap, and nothing here blocks: the
//! device is opened non-blocking. If the queue does run dry the device stops
//! (an underrun); it is prepared again and the count is kept for the log.
//!
//! When the device cannot be opened the game still runs: `Silent` mixes at the
//! frame rate and throws the samples away, so sounds end when they should.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;

use anyhow::{bail, Context, Result};
use engine_core::{Audio, AudioConfig};
use libc::{c_long, c_ulong};

const DEVICE: &str = "/dev/snd/pcmC0D0p";
/// Sound kept queued ahead of the device, in seconds.
const TARGET_QUEUE: f32 = 0.050;

const ACCESS_RW_INTERLEAVED: u32 = 3;
const FORMAT_S16_LE: u32 = 2;
const SUBFORMAT_STD: u32 = 0;
/// Indices into `HwParams::intervals`: the parameter number less 8.
const CHANNELS: usize = 2;
const RATE: usize = 3;
const PERIOD_SIZE: usize = 5;
const BUFFER_SIZE: usize = 9;
const INTERVAL_INTEGER: u32 = 1 << 2;

#[repr(C)]
#[derive(Clone, Copy)]
struct Mask {
    bits: [u32; 8],
}

impl Mask {
    fn only(bit: u32) -> Self {
        let mut bits = [0; 8];
        bits[(bit / 32) as usize] = 1 << (bit % 32);
        Self { bits }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Interval {
    min: u32,
    max: u32,
    /// Bit fields: open minimum, open maximum, integer, empty.
    flags: u32,
}

impl Interval {
    fn between(min: u32, max: u32) -> Self {
        Self {
            min,
            max,
            flags: INTERVAL_INTEGER,
        }
    }
}

/// `struct snd_pcm_hw_params`.
#[repr(C)]
struct HwParams {
    flags: u32,
    masks: [Mask; 3],
    reserved_masks: [Mask; 5],
    intervals: [Interval; 12],
    reserved_intervals: [Interval; 9],
    /// Which parameters the caller is asking about, and which changed.
    request_mask: u32,
    changed_mask: u32,
    info: u32,
    msbits: u32,
    rate_num: u32,
    rate_den: u32,
    fifo_size: c_ulong,
    reserved: [u8; 64],
}

#[cfg(target_pointer_width = "32")]
const _: () = assert!(size_of::<HwParams>() == 604);

impl HwParams {
    /// Every parameter open, as alsa-lib's "any" configuration.
    fn any() -> Self {
        let all = Mask { bits: [!0; 8] };
        let whole = Interval {
            min: 0,
            max: !0,
            flags: 0,
        };
        Self {
            flags: 0,
            masks: [all; 3],
            reserved_masks: [all; 5],
            intervals: [whole; 12],
            reserved_intervals: [whole; 9],
            request_mask: !0,
            changed_mask: 0,
            info: !0,
            msbits: 0,
            rate_num: 0,
            rate_den: 0,
            fifo_size: 0,
            reserved: [0; 64],
        }
    }
}

/// `_IOC(direction, 'A', number, size)`; direction 0 none, 2 read, 3 both.
const fn pcm_ioctl(direction: c_ulong, number: c_ulong, size: usize) -> c_ulong {
    (direction << 30) | ((size as c_ulong) << 16) | ((b'A' as c_ulong) << 8) | number
}
const PCM_HW_PARAMS: c_ulong = pcm_ioctl(3, 0x11, size_of::<HwParams>());
const PCM_DELAY: c_ulong = pcm_ioctl(2, 0x21, size_of::<c_long>());
const PCM_PREPARE: c_ulong = pcm_ioctl(0, 0x40, 0);

/// Where the mix goes.
pub(crate) enum Output {
    Device(Pcm),
    Silent(Silent),
}

impl Output {
    /// The sound device, or silence with the reason printed.
    pub(crate) fn open(config: AudioConfig) -> Self {
        match Pcm::open(config) {
            Ok(pcm) => Self::Device(pcm),
            Err(error) => {
                eprintln!("audio: no sound ({error:#}); the game runs silent");
                Self::Silent(Silent::new(config))
            }
        }
    }

    /// Mix this frame's sound. `frame_seconds` is how long the frame lasted.
    pub(crate) fn pump(&mut self, audio: &mut Audio, frame_seconds: f32) {
        match self {
            Self::Device(pcm) => pcm.pump(audio),
            Self::Silent(silent) => silent.pump(audio, frame_seconds),
        }
    }

    /// Times the device ran out of sound.
    pub(crate) fn underruns(&self) -> u32 {
        match self {
            Self::Device(pcm) => pcm.underruns,
            Self::Silent(_) => 0,
        }
    }
}

pub(crate) struct Pcm {
    file: File,
    channels: usize,
    /// Frames to keep queued.
    target: usize,
    scratch: Vec<i16>,
    underruns: u32,
}

impl Pcm {
    fn open(config: AudioConfig) -> Result<Self> {
        let file = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(DEVICE)
            .with_context(|| format!("could not open {DEVICE}"))?;

        let describe = |sizes: bool| {
            let mut params = HwParams::any();
            params.masks[0] = Mask::only(ACCESS_RW_INTERLEAVED);
            params.masks[1] = Mask::only(FORMAT_S16_LE);
            params.masks[2] = Mask::only(SUBFORMAT_STD);
            let channels = config.channels as u32;
            params.intervals[CHANNELS] = Interval::between(channels, channels);
            params.intervals[RATE] = Interval::between(config.sample_rate, config.sample_rate);
            if sizes {
                // Interrupts a few times a frame at most, and room for well
                // over the target queue.
                params.intervals[PERIOD_SIZE] = Interval::between(256, 2048);
                params.intervals[BUFFER_SIZE] = Interval::between(3072, 32768);
            }
            // SAFETY: `params` is the structure HW_PARAMS reads and writes.
            let result = unsafe { libc::ioctl(file.as_raw_fd(), PCM_HW_PARAMS as _, &mut params) };
            (result >= 0)
                .then_some(params)
                .ok_or_else(io::Error::last_os_error)
        };
        // With the sizes asked for, or with whatever the driver picks.
        let params = describe(true)
            .or_else(|_| describe(false))
            .with_context(|| {
                format!(
                    "the device does not take {} Hz, {} channels, 16-bit",
                    config.sample_rate, config.channels
                )
            })?;
        let buffer = params.intervals[BUFFER_SIZE].min as usize;
        let target = (config.sample_rate as f32 * TARGET_QUEUE) as usize;
        let period = params.intervals[PERIOD_SIZE].min as usize;
        if buffer < target + period {
            bail!("the device's buffer of {buffer} frames is too small to queue {target}");
        }
        // SAFETY: PREPARE takes no argument.
        if unsafe { libc::ioctl(file.as_raw_fd(), PCM_PREPARE as _) } < 0 {
            return Err(io::Error::last_os_error()).context("could not prepare the device");
        }
        eprintln!(
            "audio: {} Hz, {} channels, device buffer {buffer} frames, period {}, queue target {target}",
            config.sample_rate,
            config.channels,
            period
        );
        let channels = config.channels as usize;
        Ok(Self {
            file,
            channels,
            target,
            scratch: vec![0; target * channels],
            underruns: 0,
        })
    }

    fn pump(&mut self, audio: &mut Audio) {
        let mut queued: c_long = 0;
        // SAFETY: DELAY writes one long.
        let asked = unsafe { libc::ioctl(self.file.as_raw_fd(), PCM_DELAY as _, &mut queued) };
        if asked < 0 {
            // The device stopped: it ran dry (EPIPE) or was suspended.
            self.recover();
            queued = 0;
        }
        // Top the queue up to the target: a frame that ran long finds the
        // queue low and mixes more, an early one mixes less.
        let frames = self.target.saturating_sub(queued.max(0) as usize);
        if frames == 0 {
            return;
        }
        let samples = &mut self.scratch[..frames * self.channels];
        audio.fill(samples);
        // SAFETY: an `i16` slice read as its bytes, same memory and length.
        let bytes = unsafe {
            std::slice::from_raw_parts(samples.as_ptr().cast::<u8>(), size_of_val(samples))
        };
        match self.file.write(bytes) {
            // A short write means the device buffer is full; the rest of
            // this mix is lost, which the sizes above make unreachable.
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(_) => self.recover(),
        }
    }

    fn recover(&mut self) {
        self.underruns += 1;
        // SAFETY: PREPARE takes no argument.
        unsafe { libc::ioctl(self.file.as_raw_fd(), PCM_PREPARE as _) };
    }
}

/// Mixes at the frame rate and discards the result.
pub(crate) struct Silent {
    rate: f32,
    channels: usize,
    /// Fraction of a frame of sound carried to the next pump.
    carry: f32,
    scratch: Vec<i16>,
}

impl Silent {
    fn new(config: AudioConfig) -> Self {
        Self {
            rate: config.sample_rate as f32,
            channels: config.channels as usize,
            carry: 0.0,
            scratch: vec![0; (config.sample_rate as usize / 4) * config.channels as usize],
        }
    }

    fn pump(&mut self, audio: &mut Audio, frame_seconds: f32) {
        let exact = frame_seconds.clamp(0.0, 0.25) * self.rate + self.carry;
        let frames = exact as usize;
        self.carry = exact - frames as f32;
        let samples = (frames * self.channels).min(self.scratch.len());
        audio.fill(&mut self.scratch[..samples]);
    }
}
