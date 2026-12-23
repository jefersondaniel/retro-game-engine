//! The screen: frame buffers the display engine scans out, and vsync.
//!
//! Allwinner's display driver (`disp2`, `/dev/disp`) shows a *layer*: a buffer
//! of any size, scaled by hardware to a rectangle of the screen. So the game's
//! frame is drawn at its logical size (640x360, say) and the display engine
//! fills the television with it; the CPU never touches a 1080p pixel.
//!
//! Buffers come from ION (`/dev/ion`), the kernel's allocator of memory that
//! hardware can read, and reach the layer as dma-buf file descriptors. They are
//! mapped **uncached**: measured on the H133, such a mapping takes writes at
//! 918 MB/s, faster than ordinary memory, but reads at 59 MB/s. That suits
//! `engine_soft`, which only writes finished rows to the frame, and it needs no
//! cache flush before the hardware reads the buffer. Never read these pixels.
//!
//! Three buffers take turns. `present` points the layer at the one just drawn;
//! the display engine switches at a refresh, and `present` returns once the
//! switch is known. The driver gives no completion for it, only a vsync for
//! every refresh, including the two kinds that skip an update: one whose
//! interrupt arrives while the update is being handed over, and one whose
//! interrupt is served too late in the blanking. The first shows in the
//! vsync's time and the second in a counter the driver keeps, so `present`
//! checks both and waits for the next refresh when either says so
//! (`wait_until_latched`). With that, two buffers would do; the third is for
//! what is left unknown, which is a vsync that never comes (the television is
//! off) or a counter that cannot be read: the buffer drawn next was last on
//! screen two presents ago, so one unconfirmed switch never draws into the
//! picture being shown. The third costs one frame of memory (900 KiB at
//! 640x360).
//!
//! The driver connection, the vsync subscription and the screen stay for the
//! life of the `Display`; `resize` only replaces the buffers. Vsync events are
//! one switch for the whole screen in the driver, so a second `Display` opened
//! and dropped beside this one would turn them off for both.
//!
//! The layer is the one the driver's framebuffer (`/dev/fb0`) is shown on, and
//! it outlives the process. Whatever started the game, a launcher's menu say,
//! draws through the framebuffer again once the game ends, and the
//! framebuffer driver never sets the layer up again: presenting a frame
//! changes only the crop of whatever the layer holds. So `open` reads the
//! layer's settings and dropping the `Display` gives them back. Without that,
//! a menu of 1280x720 left with a 640x480 game's settings draws nothing
//! visible. Where the settings cannot be read, the layer is left showing a
//! black frame, as the game's last frame left standing looks like a game that
//! has hung.
//!
//! Vsync arrives as a kernel uevent (`VSYNC0=<nanoseconds>`, on the monotonic
//! clock) on a netlink socket, once enabled. The same socket carries every
//! other kernel event, which is how a gamepad being plugged in is noticed
//! (`take_input_change`). The ioctls and structures are from the Tina 5.4
//! kernel's `include/video/sunxi_display2.h` and `include/uapi/linux/ion.h`;
//! the sizes asserted below were printed by a C program built against those
//! headers and run on the device.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use engine_core::{log, uvec2, PhysicalScissorRect, UVec2};
use libc::{c_ulong, c_void};

const DISP_SET_BKCOLOR: c_ulong = 0x03;
const DISP_GET_SCN_WIDTH: c_ulong = 0x07;
const DISP_GET_SCN_HEIGHT: c_ulong = 0x08;
const DISP_VSYNC_EVENT_EN: c_ulong = 0x0B;
const DISP_SHADOW_PROTECT: c_ulong = 0x0D;
const DISP_LAYER_SET_CONFIG: c_ulong = 0x47;
const DISP_LAYER_GET_CONFIG: c_ulong = 0x48;
const DISP_LAYER_SET_CONFIG2: c_ulong = 0x49;

const LAYER_MODE_BUFFER: u32 = 0;
/// Bytes in memory: R, G, B, A, the order `engine_soft` draws.
const DISP_FORMAT_ABGR_8888: u32 = 0x01;
const DISP_BT709: u32 = 0x101;
/// The layer the driver's own framebuffer uses: channel 1 has a scaler and
/// takes RGB formats.
const CHANNEL: u32 = 1;
const LAYER: u32 = 0;
const SCREEN: c_ulong = 0;

const ION_IOC_ALLOC: c_ulong = 0xC018_4900;
const ION_IOC_HEAP_QUERY: c_ulong = 0xC018_4908;
const ION_HEAP_TYPE_SYSTEM: u32 = 0;

#[repr(C)]
#[derive(Default)]
struct IonAllocation {
    len: u64,
    heap_id_mask: u32,
    /// Zero: not cached.
    flags: u32,
    fd: u32,
    unused: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct IonHeap {
    name: [u8; 32],
    kind: u32,
    id: u32,
    reserved: [u32; 3],
}

#[repr(C)]
#[derive(Default)]
struct IonHeapQuery {
    count: u32,
    reserved0: u32,
    heaps: u64,
    reserved: [u32; 2],
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Rect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

/// A rectangle in 32.32 fixed point.
#[repr(C)]
#[derive(Default)]
struct Rect64 {
    x: i64,
    y: i64,
    width: u64,
    height: u64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct PlaneSize {
    width: u32,
    height: u32,
}

/// `struct disp_fb_info2`.
#[repr(C)]
#[derive(Default)]
struct FrameInfo {
    fd: i32,
    size: [PlaneSize; 3],
    align: [u32; 3],
    format: u32,
    color_space: u32,
    trd_right_fd: i32,
    pre_multiply: u8,
    crop: Rect64,
    flags: u32,
    scan: u32,
    eotf: u32,
    depth: i32,
    fbd_en: u32,
    lbc_en: u32,
    lbc_info: [u32; 4],
    metadata_fd: i32,
    metadata_size: u32,
    metadata_flag: u32,
}

/// `struct disp_layer_info2`. `frame` stands for the C union of a colour and
/// a frame; the trailing fields (asynchronous time warp, transform, noise
/// reduction) stay zero.
#[repr(C)]
#[derive(Default)]
struct LayerInfo {
    mode: u32,
    zorder: u8,
    alpha_mode: u8,
    alpha_value: u8,
    screen_win: Rect,
    b_trd_out: u8,
    out_trd_mode: u32,
    frame: FrameInfo,
    id: u32,
    atw: [u32; 5],
    transform: u32,
    snr: [u32; 7],
}

/// `struct disp_layer_config2`.
#[repr(C)]
#[derive(Default)]
struct LayerConfig {
    info: LayerInfo,
    enable: u8,
    channel: u32,
    layer_id: u32,
}

/// `struct disp_layer_config`, the older form of a layer's settings, kept
/// whole as the driver gave it: only the layer it names is looked at. Unlike
/// `disp_layer_config2` it holds the buffer's address, which is how the
/// framebuffer is shown. Read through the newer call, the framebuffer's
/// settings come back with no buffer at all (a descriptor of -911), and given
/// back that way the layer would go on showing this process's last buffer.
#[repr(C, align(8))]
#[derive(Clone, Copy)]
struct FoundLayer {
    info: [u8; 192],
    enable: u8,
    channel: u32,
    layer_id: u32,
}

impl FoundLayer {
    /// A request for the settings of the layer frames are shown on.
    fn asking() -> Self {
        Self {
            info: [0; 192],
            enable: 0,
            channel: CHANNEL,
            layer_id: LAYER,
        }
    }
}

// The layouts the device's kernel reads. Checked where a 64-bit integer is
// aligned to eight bytes, as on ARM; 32-bit x86 packs them tighter, and this
// driver does not exist there.
#[cfg(not(target_arch = "x86"))]
const _: () = {
    assert!(size_of::<IonAllocation>() == 24);
    assert!(size_of::<IonHeap>() == 52);
    assert!(size_of::<FrameInfo>() == 144);
    assert!(size_of::<LayerInfo>() == 232);
    assert!(size_of::<LayerConfig>() == 248);
    assert!(std::mem::offset_of!(FrameInfo, crop) == 56);
    assert!(std::mem::offset_of!(LayerInfo, frame) == 32);
    assert!(std::mem::offset_of!(LayerConfig, enable) == 232);
    assert!(size_of::<FoundLayer>() == 208);
    assert!(std::mem::offset_of!(FoundLayer, enable) == 192);
    assert!(std::mem::offset_of!(FoundLayer, channel) == 196);
};

/// One frame buffer: ION memory mapped for writing, and the descriptor the
/// display engine reads it through.
struct Buffer {
    fd: OwnedFd,
    map: *mut u8,
    len: usize,
}

impl Buffer {
    fn new(ion: &File, heap_mask: u32, len: usize) -> Result<Self> {
        let mut request = IonAllocation {
            len: len as u64,
            heap_id_mask: heap_mask,
            ..IonAllocation::default()
        };
        // SAFETY: `request` is the structure ION_IOC_ALLOC reads and writes.
        let result = unsafe { libc::ioctl(ion.as_raw_fd(), ION_IOC_ALLOC, &mut request) };
        if result < 0 {
            return Err(io::Error::last_os_error()).context("ION could not allocate a frame");
        }
        // SAFETY: on success `fd` is a new descriptor this process owns.
        let fd = unsafe { OwnedFd::from_raw_fd(request.fd as RawFd) };
        // SAFETY: a fresh shared mapping of `len` bytes of the buffer.
        let map = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd.as_raw_fd(),
                0,
            )
        };
        if map == libc::MAP_FAILED {
            return Err(io::Error::last_os_error()).context("could not map a frame");
        }
        let mut buffer = Self {
            fd,
            map: map.cast(),
            len,
        };
        buffer.pixels().fill(0);
        Ok(buffer)
    }

    fn pixels(&mut self) -> &mut [u8] {
        // SAFETY: the mapping is `len` bytes, lives as long as `self`, and
        // `&mut self` makes this the only reference to it in the process.
        unsafe { std::slice::from_raw_parts_mut(self.map, self.len) }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: the mapping made in `new`; nothing borrows it past `self`.
        unsafe { libc::munmap(self.map.cast::<c_void>(), self.len) };
    }
}

/// Where the next set of buffer names starts (`Display::back_key`).
static NEXT_KEY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Buffers that take turns; see the module comment for why three.
const BUFFERS: usize = 3;
/// Sets of buffers replaced by resizes that are kept while no frame is
/// confirmed on screen.
const RETIRED_SETS: usize = 2;
/// Vsyncs waited for one update to be on screen before going on without
/// knowing: each must have skipped it, one after another.
const LATCH_WAITS: u32 = 6;
/// How far after its interrupt a vsync's time can be: the blanking before
/// the picture's first line. That is 0.67 ms at 1080p60 and 720p60, the
/// modes with a refresh of 60 a second and 720 lines or more; up to 1.7 ms
/// at the others HDMI has (0.8 at 1080p50, 1.4 at 480p60, 1.6 at 576p50,
/// 1.7 at 1080p24). A frame handed over closer to the vsync than this waits
/// for the next one, so it is not made longer than it must be.
const HANDOVER_AT_60: Duration = Duration::from_millis(1);
const HANDOVER: Duration = Duration::from_millis(2);
/// A refresh shorter than this is 60 a second.
const LONGEST_60TH: Duration = Duration::from_millis(18);
/// The driver's status page. Among much else it has a line of counters,
/// `err:0 skip:56 irq:269691 ...`, separated by tabs.
const HEALTH: &str = "/sys/class/disp/disp/attr/sys";
/// How long to wait for a vsync before carrying on without one.
const VSYNC_TIMEOUT: Duration = Duration::from_millis(100);

/// The game's frame on the television.
pub(crate) struct Display {
    disp: File,
    ion: File,
    heap_mask: u32,
    vsync: OwnedFd,
    screen: UVec2,
    rotated_panel: bool,
    buffers: [Buffer; BUFFERS],
    /// The buffer to draw next. The one before it is on screen or about to
    /// be; the one after it was on screen two presents ago.
    back: usize,
    /// A number no other buffer of this process has had; the buffers are
    /// `first_key`, `first_key + 1`, and so on.
    first_key: u64,
    size: UVec2,
    /// The buffers a `resize` replaced, kept until the next frame is on
    /// screen: the display engine may still be reading one of them.
    retired: Vec<[Buffer; BUFFERS]>,
    /// The bars' colour the driver was last given.
    bars: Option<[u8; 3]>,
    /// The layer's place on the screen at the last present, for the black
    /// frame shown on the way out.
    window: PhysicalScissorRect,
    /// A kernel event about an input device arrived.
    input_changed: bool,
    /// The driver's own account of itself (`HEALTH`), for its count of
    /// refreshes that skipped an update; `None` where it cannot be read.
    health: Option<File>,
    /// That count as of the last look.
    skips: Option<u64>,
    /// Whether the last update shown is known to be on screen.
    latched: bool,
    /// The last vsync heard, and the time from the one before it to it.
    heard: Option<Duration>,
    period: Option<Duration>,
    /// Whether a frame from the current buffers has been handed to the
    /// display engine: until one has, none of them can be on screen.
    submitted: bool,
    /// The layer's settings before the first frame, given back on drop
    /// (see the module comment). `None` where the driver would not say.
    found: Option<FoundLayer>,
}

impl Display {
    /// Take over the screen for frames of `size` pixels.
    pub(crate) fn open(size: UVec2, sjgam_controls: bool) -> Result<Self> {
        let disp = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/disp")
            .context("could not open /dev/disp, the Allwinner display driver")?;
        let ion = File::open("/dev/ion").context("could not open /dev/ion")?;

        let screen = uvec2(
            disp_call(&disp, DISP_GET_SCN_WIDTH, [SCREEN, 0, 0])? as u32,
            disp_call(&disp, DISP_GET_SCN_HEIGHT, [SCREEN, 0, 0])? as u32,
        );
        ensure!(
            screen.x > 0 && screen.y > 0,
            "the display reports no screen"
        );

        let rotated_panel = is_rotated_panel(sjgam_controls, screen);
        if rotated_panel {
            log::info!("display: rotating {}x{} SJGAM panel", screen.x, screen.y);
        }
        let found = found_layer(&disp);
        let heap_mask = system_heap(&ion)?;
        let buffers = allocate(&ion, heap_mask, size)?;
        let vsync = open_vsync(&disp)?;
        Ok(Self {
            disp,
            ion,
            heap_mask,
            vsync,
            screen,
            rotated_panel,
            buffers,
            back: 0,
            first_key: next_keys(),
            size,
            retired: Vec::new(),
            bars: None,
            window: PhysicalScissorRect {
                x: 0,
                y: 0,
                width: screen.x,
                height: screen.y,
            },
            input_changed: false,
            health: File::open(HEALTH).ok(),
            skips: None,
            latched: false,
            heard: None,
            period: None,
            submitted: false,
            found,
        })
    }

    /// Draw frames of `size` pixels from now on. The picture on screen stays
    /// until the next `present`.
    pub(crate) fn resize(&mut self, size: UVec2) -> Result<()> {
        // The new ones first: if they cannot be had, the old ones still work.
        let buffers = allocate(&self.ion, self.heap_mask, size)?;
        // The old ones are kept until a frame from the new ones is known to
        // be on screen: one of them may be what the screen shows. Unless no
        // frame was ever shown from them; and while no frame is confirmed
        // at all (the television is off), only the newest sets are kept, so
        // that resizes do not add up to all the memory there is.
        let old = std::mem::replace(&mut self.buffers, buffers);
        if std::mem::take(&mut self.submitted) {
            if self.retired.len() == RETIRED_SETS {
                self.retired.remove(0);
            }
            self.retired.push(old);
        }
        self.size = size;
        self.back = 0;
        // New memory, so new names: nothing is known about what it holds.
        self.first_key = next_keys();
        Ok(())
    }

    /// The size of frames, in pixels.
    pub(crate) fn size(&self) -> UVec2 {
        self.size
    }

    /// Output size in the game's orientation.
    pub(crate) fn screen(&self) -> UVec2 {
        self.scanout_size(self.screen)
    }

    /// Whether the logical frame must be rotated before scanout.
    pub(crate) fn rotated_panel(&self) -> bool {
        self.rotated_panel
    }

    fn scanout_size(&self, size: UVec2) -> UVec2 {
        if self.rotated_panel {
            uvec2(size.y, size.x)
        } else {
            size
        }
    }

    fn scanout_window(&self, window: PhysicalScissorRect) -> PhysicalScissorRect {
        if self.rotated_panel {
            rotate_window(window, self.screen.x)
        } else {
            window
        }
    }

    /// A name for the back buffer that no other buffer has had, for
    /// `engine_soft::FrameBuffer::kept_as`: only this renderer writes these
    /// buffers, so it can leave alone the bands a buffer already holds.
    pub(crate) fn back_key(&self) -> u64 {
        self.first_key + self.back as u64
    }

    /// Give the buffers new names: something other than the renderer wrote
    /// into them, so what it remembers of their contents no longer holds.
    pub(crate) fn forget_contents(&mut self) {
        self.first_key = next_keys();
    }

    /// The pixels to draw the next frame into: rows of the scanout width, four
    /// bytes each. Write-only memory in practice: reads are very slow, and
    /// what it holds is the frame three presents back.
    pub(crate) fn back_buffer(&mut self) -> &mut [u8] {
        self.buffers[self.back].pixels()
    }

    /// Transfer a frame drawn in ordinary memory into the scanout buffer.
    pub(crate) fn write_frame(&mut self, pixels: &[u8]) {
        if self.rotated_panel {
            let size = self.size;
            rotate_pixels(pixels, self.back_buffer(), size);
        } else {
            self.back_buffer().copy_from_slice(pixels);
        }
        // An indirect write invalidates the renderer's cached buffer contents.
        self.forget_contents();
    }

    /// Show the back buffer in `window`, a rectangle of the screen (it may
    /// reach past the screen's edges), with `bars` as the colour around it,
    /// and wait for a vsync. Returns that vsync's time on the monotonic
    /// clock, or `None` when none arrived in a tenth of a second (the
    /// television is off, say), so the caller can keep its own time.
    pub(crate) fn present(
        &mut self,
        window: PhysicalScissorRect,
        bars: [u8; 3],
    ) -> Result<Option<Duration>> {
        if self.bars != Some(bars) {
            self.set_bars(bars);
        }
        self.window = self.scanout_window(window);
        let Some(submitted) = self.show(self.back)? else {
            // Nothing of the frame is on the screen, so there is no layer to
            // point at it. A viewport fitted to the screen never is: the
            // picture stays, and the buffer is drawn into again.
            return Ok(self.wait_for_vsync_after(monotonic_now()));
        };
        self.back = (self.back + 1) % BUFFERS;
        self.submitted = true;
        let shown = self.wait_until_latched(submitted);
        if self.latched {
            self.retired.clear();
        }
        Ok(shown)
    }

    /// Leave the last frame's pixels on screen and wait for the next vsync,
    /// for a frame that repeats the last one. `window` and `bars` are as for
    /// `present`: where the picture goes can change while its pixels do not.
    /// Returns as `present` does.
    pub(crate) fn hold(
        &mut self,
        window: PhysicalScissorRect,
        bars: [u8; 3],
    ) -> Result<Option<Duration>> {
        if self.bars != Some(bars) {
            self.set_bars(bars);
        }
        let window = self.scanout_window(window);
        if self.window == window {
            return Ok(self.wait_for_vsync_after(monotonic_now()));
        }
        self.window = window;
        // The buffer shown last, in its new place.
        let front = (self.back + BUFFERS - 1) % BUFFERS;
        Ok(match self.show(front)? {
            Some(submitted) => self.wait_until_latched(submitted),
            None => self.wait_for_vsync_after(monotonic_now()),
        })
    }

    /// Wait for the vsync at which an update `submitted` by `show` is on
    /// screen, and return its time; `None` as `wait_for_vsync_after`.
    /// `self.latched` says whether it is known to be.
    ///
    /// The driver applies an update at a refresh and reports every refresh
    /// as a vsync, applied or not. It does not apply one in two cases
    /// (`sync_event_proc` in the Tina kernel's `disp_display.c`):
    ///
    /// - The refresh interrupt arrived while the update was being handed
    ///   over.
    /// - The interrupt was served too late in the blanking to load the
    ///   registers. The driver counts these, before it reports the vsync.
    ///
    /// So a vsync shows the update when its interrupt came after a moment
    /// at which the handover was over and the count was known, and the
    /// count has not moved since. A vsync's time is its interrupt's moved to
    /// where the picture's first line is, at most `HANDOVER` later, so "its
    /// interrupt came after" is "its time is more than `HANDOVER` after".
    /// A vsync that fails either test (one that was already queued, one in
    /// the handover, one that skipped) is passed over and the next judged
    /// against a new moment and a new count.
    ///
    /// What ends this without an answer is no vsync at all, which is a
    /// screen that is not being drawn, or a count that cannot be read; the
    /// third buffer is for those. With vsyncs arriving, it ends unconfirmed
    /// only after `LATCH_WAITS` refreshes in a row each skipped, and one in
    /// some thousands does.
    fn wait_until_latched(&mut self, (_, released): (Duration, Duration)) -> Option<Duration> {
        self.latched = false;
        // The count as of the last frame will do for the first look: a skip
        // since then makes this one wait a refresh more, no worse.
        let mut known = match self.skips {
            Some(count) => Some(count),
            None => self.read_skips(),
        };
        let mut since = released;
        let mut last = None;
        let sixtieths = self.period.is_some_and(|period| period < LONGEST_60TH);
        let handover = match sixtieths && self.screen.y >= 720 {
            true => HANDOVER_AT_60,
            false => HANDOVER,
        };
        for _ in 0..LATCH_WAITS {
            let vsync = self.wait_for_vsync_after(since + handover)?;
            self.skips = self.read_skips();
            if known.is_none() || self.skips.is_none() {
                // No count to go by: the time is all there is.
                return Some(vsync);
            }
            if self.skips == known {
                self.latched = true;
                return Some(vsync);
            }
            (known, since, last) = (self.skips, monotonic_now(), Some(vsync));
        }
        last
    }

    /// The driver's count of refreshes that skipped an update.
    fn read_skips(&mut self) -> Option<u64> {
        use std::os::unix::fs::FileExt;
        let mut text = [0u8; 2048];
        let read = self.health.as_ref()?.read_at(&mut text, 0).ok()?;
        skips_in(&text[..read])
    }

    /// Whether an input device was plugged in or removed since the last call.
    pub(crate) fn take_input_change(&mut self) -> bool {
        std::mem::take(&mut self.input_changed)
    }

    /// The colour of the screen around the layer: the display engine's
    /// background colour. A driver that refuses is left with its black.
    ///
    /// Not confirmed on the H133: its driver accepts the call, and the
    /// display engine's own screenshot still shows black there. Either the
    /// screenshot leaves the background out or the engine never shows it;
    /// nobody has looked at the television. A second layer of one colour
    /// under the frame is not the answer: enabling one on the video channel
    /// put the display engine into an error state that blanked the picture
    /// until the system was restarted.
    fn set_bars(&mut self, [red, green, blue]: [u8; 3]) {
        // `struct disp_color`: alpha, red, green, blue.
        let colour = [0xffu8, red, green, blue];
        let pointer = colour.as_ptr() as c_ulong;
        if let Err(error) = disp_call(&self.disp, DISP_SET_BKCOLOR, [SCREEN, pointer, 0]) {
            // Said once: `bars` is set either way, so this is not retried.
            if self.bars.is_none() {
                log::warn!("display: the screen around the frame stays black ({error:#})");
            }
        }
        self.bars = Some([red, green, blue]);
    }

    /// Point the layer at buffer `index`, in `self.window`. Returns the
    /// monotonic time just before the update was handed to the display
    /// engine and just after: it switches at a vsync after the first (see
    /// `wait_until_latched`). `None` when no part of the window is on the
    /// screen, and nothing was done.
    fn show(&mut self, index: usize) -> Result<Option<(Duration, Duration)>> {
        let size = self.scanout_size(self.size);
        let Some((window, crop)) = visible(self.window, self.screen, size) else {
            return Ok(None);
        };
        let mut config = LayerConfig {
            enable: 1,
            channel: CHANNEL,
            layer_id: LAYER,
            ..LayerConfig::default()
        };
        let info = &mut config.info;
        info.mode = LAYER_MODE_BUFFER;
        info.zorder = 16;
        // Global alpha, fully opaque: the frame's own alpha is not coverage
        // of anything behind the layer.
        info.alpha_mode = 1;
        info.alpha_value = 0xff;
        info.screen_win = window;
        info.frame.fd = self.buffers[index].fd.as_raw_fd();
        info.frame.format = DISP_FORMAT_ABGR_8888;
        info.frame.size[0] = PlaneSize {
            width: size.x,
            height: size.y,
        };
        info.frame.align[0] = 4;
        info.frame.crop = crop;
        info.frame.color_space = DISP_BT709;

        let pointer = &config as *const LayerConfig as c_ulong;
        let times = self.update(DISP_LAYER_SET_CONFIG2, pointer)?;
        Ok(Some(times))
    }

    /// Hand the layer settings at `pointer` to the driver with `command`, as
    /// one update. Returns the monotonic time just before the update and
    /// just after it was released, for `wait_until_latched`.
    fn update(&self, command: c_ulong, pointer: c_ulong) -> Result<(Duration, Duration)> {
        // Shadow protect makes the update land whole at one vsync.
        disp_call(&self.disp, DISP_SHADOW_PROTECT, [SCREEN, 1, 0])?;
        let updated = disp_call(&self.disp, command, [SCREEN, pointer, 1]);
        // Read before the update is released: a vsync right after the
        // release must count, or a frame would wait for the one after it.
        let asked = monotonic_now();
        disp_call(&self.disp, DISP_SHADOW_PROTECT, [SCREEN, 0, 0])?;
        let released = monotonic_now();
        updated.context("the display rejected the layer's settings")?;
        Ok((asked, released))
    }

    /// Show a black frame in the game's place.
    fn leave_black(&mut self) {
        self.back_buffer().fill(0);
        if let Ok(Some(submitted)) = self.show(self.back) {
            self.wait_until_latched(submitted);
        }
    }

    /// The time of the first vsync after `after`, both on the monotonic
    /// clock. Events queued from before are skipped. `None` when none came
    /// within `VSYNC_TIMEOUT`, whatever else arrived meanwhile, or when the
    /// socket has failed.
    fn wait_for_vsync_after(&mut self, after: Duration) -> Option<Duration> {
        let deadline = monotonic_now() + VSYNC_TIMEOUT;
        let mut message = [0u8; 2048];
        loop {
            let left = deadline.checked_sub(monotonic_now())?;
            let mut poll = libc::pollfd {
                fd: self.vsync.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // Rounded up, so the last wait is not a spin of zero timeouts.
            let wait = left.as_millis() as libc::c_int + 1;
            // SAFETY: one valid pollfd.
            match unsafe { libc::poll(&mut poll, 1, wait) } {
                0 => return None,
                // A signal: the loop ends at the deadline at the latest.
                result if result < 0 => {
                    if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                        return None;
                    }
                    continue;
                }
                _ => {}
            }
            // SAFETY: `message` is writable for its length.
            let received = unsafe {
                libc::recv(
                    self.vsync.as_raw_fd(),
                    message.as_mut_ptr().cast(),
                    message.len(),
                    libc::MSG_DONTWAIT,
                )
            };
            if received < 0 {
                match io::Error::last_os_error().raw_os_error() {
                    // A full socket buffer dropped events, among them perhaps
                    // one about a gamepad; the next vsync will do.
                    Some(libc::ENOBUFS) => self.input_changed = true,
                    Some(libc::EINTR | libc::EAGAIN) => {}
                    _ => return None,
                }
                continue;
            }
            let message = &message[..received as usize];
            match vsync_time(message) {
                Some(time) => {
                    if let Some(before) = self.heard.filter(|before| *before < time) {
                        self.period = Some(time - before);
                    }
                    self.heard = Some(time);
                    if time > after {
                        return Some(time);
                    }
                }
                None => self.input_changed |= is_about_input(message),
            }
        }
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        self.set_bars([0, 0, 0]);
        // Give the layer back as it was found. The wait keeps the buffers,
        // freed after this, until the display engine has stopped reading
        // them.
        let given_back = self.found.is_some_and(|found| {
            let pointer = &found as *const FoundLayer as c_ulong;
            match self.update(DISP_LAYER_SET_CONFIG, pointer) {
                Ok(times) => {
                    self.wait_until_latched(times);
                    true
                }
                Err(error) => {
                    log::warn!("display: the layer could not be given back ({error:#})");
                    false
                }
            }
        });
        if !given_back {
            self.leave_black();
        }
        let _ = disp_call(&self.disp, DISP_VSYNC_EVENT_EN, [SCREEN, 0, 0]);
    }
}

/// The `skip:` counter of the driver's status page: refreshes whose interrupt
/// came too late to apply an update.
fn skips_in(page: &[u8]) -> Option<u64> {
    const LABEL: &[u8] = b"\tskip:";
    let at = page.windows(LABEL.len()).position(|part| part == LABEL)?;
    let digits = &page[at + LABEL.len()..];
    let end = digits.iter().position(|byte| !byte.is_ascii_digit())?;
    std::str::from_utf8(&digits[..end]).ok()?.parse().ok()
}

fn next_keys() -> u64 {
    NEXT_KEY.fetch_add(BUFFERS as u64, std::sync::atomic::Ordering::Relaxed)
}

fn allocate(ion: &File, heap_mask: u32, size: UVec2) -> Result<[Buffer; BUFFERS]> {
    ensure!(size.x > 0 && size.y > 0, "a frame needs a size");
    let len = size.x as usize * size.y as usize * 4;
    Ok([
        Buffer::new(ion, heap_mask, len)?,
        Buffer::new(ion, heap_mask, len)?,
        Buffer::new(ion, heap_mask, len)?,
    ])
}

fn is_rotated_panel(sjgam_controls: bool, screen: UVec2) -> bool {
    // MyMinUI's M21/M22 platform uses a quarter-turn on the M22 LCD.
    // The M21 panel and HDMI output report landscape dimensions.
    sjgam_controls && screen.x < screen.y
}

/// The panel presents scanout counterclockwise. Rotate the frame and its
/// window clockwise in scanout coordinates, including any off-screen edges.
fn rotate_window(window: PhysicalScissorRect, scanout_width: u32) -> PhysicalScissorRect {
    let bottom = i64::from(window.y) + i64::from(window.height);
    let x = i64::from(scanout_width) - bottom;
    PhysicalScissorRect {
        x: x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        y: window.x,
        width: window.height,
        height: window.width,
    }
}

fn rotate_pixels(source: &[u8], destination: &mut [u8], size: UVec2) {
    const TILE: usize = 16;
    let (width, height) = (size.x as usize, size.y as usize);
    let (source, _) = source.as_chunks::<4>();
    let (destination, _) = destination.as_chunks_mut::<4>();
    for top in (0..height).step_by(TILE) {
        let bottom = (top + TILE).min(height);
        for left in (0..width).step_by(TILE) {
            let right = (left + TILE).min(width);
            for x in left..right {
                // Finish a contiguous run of scanout pixels before
                // moving on to the next row of write-only ION memory.
                let start = x * height;
                for y in (top..bottom).rev() {
                    destination[start + height - 1 - y] = source[y * width + x];
                }
            }
        }
    }
}

/// The part of `window` that is on the `screen`, and the part of a `frame`
/// stretched over the window that shows there, in 32.32 fixed point. `None`
/// when nothing is on the screen.
fn visible(window: PhysicalScissorRect, screen: UVec2, frame: UVec2) -> Option<(Rect, Rect64)> {
    let (left, top) = (window.x.max(0) as i64, window.y.max(0) as i64);
    let right = (window.x as i64 + window.width as i64).min(screen.x as i64);
    let bottom = (window.y as i64 + window.height as i64).min(screen.y as i64);
    if right <= left || bottom <= top {
        return None;
    }
    // Frame pixels per window pixel, as a ratio: `frame / window`.
    let across = |pixels: i64| ((pixels as u128) << 32) * frame.x as u128 / window.width as u128;
    let down = |pixels: i64| ((pixels as u128) << 32) * frame.y as u128 / window.height as u128;
    Some((
        Rect {
            x: left as i32,
            y: top as i32,
            width: (right - left) as u32,
            height: (bottom - top) as u32,
        },
        Rect64 {
            x: across(left - window.x as i64) as i64,
            y: down(top - window.y as i64) as i64,
            width: across(right - left) as u64,
            height: down(bottom - top) as u64,
        },
    ))
}

/// The settings of the layer frames are shown on, as the driver has them now;
/// `None`, said once in the log, where it will not say.
fn found_layer(disp: &File) -> Option<FoundLayer> {
    let mut layer = FoundLayer::asking();
    let pointer = &mut layer as *mut FoundLayer as c_ulong;
    match disp_call(disp, DISP_LAYER_GET_CONFIG, [SCREEN, pointer, 1]) {
        Ok(_) => Some(layer),
        Err(error) => {
            log::warn!("display: the layer's settings could not be read, so a black frame is left on it at the end ({error:#})");
            None
        }
    }
}

/// One call into the display driver, which takes four `unsigned long`s.
fn disp_call(disp: &File, command: c_ulong, arguments: [c_ulong; 3]) -> Result<i64> {
    let mut block = [arguments[0], arguments[1], arguments[2], 0];
    // SAFETY: every display ioctl reads four longs from its argument; where
    // one of them is a pointer, the caller keeps what it points to alive.
    let result = unsafe { libc::ioctl(disp.as_raw_fd(), command as _, block.as_mut_ptr()) };
    if result < 0 {
        bail!(
            "display call {command:#x} failed: {}",
            io::Error::last_os_error()
        );
    }
    Ok(result as i64)
}

/// The mask selecting ION's system heap: ordinary pages, which the display
/// engine reads through its IOMMU. The other heap is 8 MiB of contiguous
/// memory, too scarce to spend on frames.
fn system_heap(ion: &File) -> Result<u32> {
    let mut heaps = [IonHeap::default(); 16];
    let mut query = IonHeapQuery {
        count: heaps.len() as u32,
        heaps: heaps.as_mut_ptr() as usize as u64,
        ..IonHeapQuery::default()
    };
    // SAFETY: `query` points at `count` writable heap records.
    if unsafe { libc::ioctl(ion.as_raw_fd(), ION_IOC_HEAP_QUERY, &mut query) } < 0 {
        return Err(io::Error::last_os_error()).context("could not list ION heaps");
    }
    heaps[..(query.count as usize).min(heaps.len())]
        .iter()
        .find(|heap| heap.kind == ION_HEAP_TYPE_SYSTEM)
        .map(|heap| 1 << heap.id)
        .context("ION has no system heap")
}

/// A socket that receives the kernel's vsync events, with events turned on.
fn open_vsync(disp: &File) -> Result<OwnedFd> {
    // SAFETY: plain socket calls; the descriptor is owned from here on.
    let socket = unsafe {
        let fd = libc::socket(
            libc::AF_NETLINK,
            libc::SOCK_DGRAM | libc::SOCK_CLOEXEC,
            libc::NETLINK_KOBJECT_UEVENT,
        );
        if fd < 0 {
            return Err(io::Error::last_os_error()).context("could not open a uevent socket");
        }
        OwnedFd::from_raw_fd(fd)
    };
    // SAFETY: a zeroed sockaddr_nl is valid; group 1 is the kernel's uevents.
    let bound = unsafe {
        let mut address: libc::sockaddr_nl = std::mem::zeroed();
        address.nl_family = libc::AF_NETLINK as u16;
        address.nl_groups = 1;
        libc::bind(
            socket.as_raw_fd(),
            (&address as *const libc::sockaddr_nl).cast(),
            size_of::<libc::sockaddr_nl>() as u32,
        )
    };
    if bound < 0 {
        return Err(io::Error::last_os_error()).context("could not listen for uevents");
    }
    disp_call(disp, DISP_VSYNC_EVENT_EN, [SCREEN, 1, 0])?;
    Ok(socket)
}

/// Whether a uevent is about an input device coming or going.
fn is_about_input(message: &[u8]) -> bool {
    message
        .split(|&byte| byte == 0)
        .any(|field| field == b"SUBSYSTEM=input")
}

/// The time in a uevent's `VSYNC0=<nanoseconds>` field, if it has one. A
/// uevent is a run of NUL-terminated strings.
fn vsync_time(message: &[u8]) -> Option<Duration> {
    message
        .split(|&byte| byte == 0)
        .find_map(|field| field.strip_prefix(b"VSYNC0="))
        .and_then(|digits| std::str::from_utf8(digits).ok())
        .and_then(|digits| digits.parse().ok())
        .map(Duration::from_nanos)
}

pub(crate) fn monotonic_now() -> Duration {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is a valid timespec to fill.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skip_count_is_read_from_the_status_page() {
        // As the H133 prints it; `umap skip[0]` and `vsync_skip:3` are
        // other things.
        let page = b"dmabuf: cache[2] cache max[3] umap skip[0] umap skip max[4]\n\
            \thdmi output mode(10)\tfps:60.6\t1920x1080\n\
            \terr:0\tskip:56\tirq:269691\tvsync:42509\tvsync_skip:3\t\n";
        assert_eq!(skips_in(page), Some(56));
        assert_eq!(skips_in(b"\tvsync_skip:3\t"), None);
        assert_eq!(skips_in(b""), None);
    }

    fn rect(x: i32, y: i32, width: u32, height: u32) -> PhysicalScissorRect {
        PhysicalScissorRect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn sjgam_portrait_scanout_rotates_frame_and_window_clockwise() {
        assert!(is_rotated_panel(true, uvec2(720, 1280)));
        assert!(!is_rotated_panel(true, uvec2(1280, 720)));
        assert!(!is_rotated_panel(false, uvec2(720, 1280)));
        let pixels = [[1; 4], [2; 4], [3; 4], [4; 4], [5; 4], [6; 4]];
        let mut scanout = [[0; 4]; 6];
        rotate_pixels(
            pixels.as_flattened(),
            scanout.as_flattened_mut(),
            uvec2(3, 2),
        );
        assert_eq!(scanout, [[4; 4], [1; 4], [5; 4], [2; 4], [6; 4], [3; 4]]);
        assert_eq!(rotate_window(rect(1, 2, 4, 5), 10), rect(3, 1, 5, 4));
        assert_eq!(
            rotate_window(rect(-40, 120, 1360, 480), 720),
            rect(120, -40, 480, 1360)
        );
    }

    #[test]
    fn a_window_on_the_screen_shows_the_whole_frame() {
        let (window, crop) =
            visible(rect(240, 0, 1440, 1080), uvec2(1920, 1080), uvec2(320, 240)).unwrap();
        assert_eq!(
            (window.x, window.y, window.width, window.height),
            (240, 0, 1440, 1080)
        );
        assert_eq!((crop.x, crop.y), (0, 0));
        assert_eq!((crop.width, crop.height), (320 << 32, 240 << 32));
    }

    #[test]
    fn a_window_past_the_screen_shows_the_part_of_the_frame_that_is_on_it() {
        // A 640x360 frame shown 2560 wide, centred: the middle three quarters.
        let (window, crop) = visible(
            rect(-320, -180, 2560, 1440),
            uvec2(1920, 1080),
            uvec2(640, 360),
        )
        .unwrap();
        assert_eq!(
            (window.x, window.y, window.width, window.height),
            (0, 0, 1920, 1080)
        );
        assert_eq!((crop.x, crop.y), (80 << 32, 45 << 32));
        assert_eq!((crop.width, crop.height), (480 << 32, 270 << 32));
        assert!(visible(rect(2000, 0, 100, 100), uvec2(1920, 1080), uvec2(8, 8)).is_none());
        assert!(visible(rect(0, 0, 0, 100), uvec2(1920, 1080), uvec2(8, 8)).is_none());
    }

    #[test]
    fn vsync_events_carry_their_time_and_input_events_are_told_apart() {
        let vsync = b"change@/devices/platform/soc/disp\0ACTION=change\0VSYNC0=123456789\0";
        assert_eq!(vsync_time(vsync), Some(Duration::from_nanos(123_456_789)));
        assert!(!is_about_input(vsync));
        let pad = b"add@/devices/usb/input/input5/event3\0ACTION=add\0SUBSYSTEM=input\0";
        assert_eq!(vsync_time(pad), None);
        assert!(is_about_input(pad));
    }
}
