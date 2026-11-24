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
//! Two buffers alternate. `present` points the layer at the one just drawn; the
//! display engine switches at the next vsync, and `present` returns once that
//! vsync has happened, when the other buffer is free to draw into. When the
//! display is dropped it shows a black frame: the layer outlives the process.
//!
//! Vsync arrives as a kernel uevent (`VSYNC0=<nanoseconds>`, on the monotonic
//! clock) on a netlink socket, once enabled. The ioctls and structures are
//! from the Tina 5.4 kernel's `include/video/sunxi_display2.h` and
//! `include/uapi/linux/ion.h`; the sizes asserted below were printed by a C
//! program built against those headers and run on the device.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use engine_core::{uvec2, UVec2};
use libc::{c_ulong, c_void};

const DISP_GET_SCN_WIDTH: c_ulong = 0x07;
const DISP_GET_SCN_HEIGHT: c_ulong = 0x08;
const DISP_VSYNC_EVENT_EN: c_ulong = 0x0B;
const DISP_SHADOW_PROTECT: c_ulong = 0x0D;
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

const _: () = assert!(size_of::<IonAllocation>() == 24);
const _: () = assert!(size_of::<IonHeap>() == 52);
const _: () = assert!(size_of::<FrameInfo>() == 144);
const _: () = assert!(size_of::<LayerInfo>() == 232);
const _: () = assert!(size_of::<LayerConfig>() == 248);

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

/// Where the next display's buffer names start (`Display::back_key`).
static NEXT_KEY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The game's frame on the television.
pub(crate) struct Display {
    disp: File,
    vsync: OwnedFd,
    buffers: [Buffer; 2],
    /// The buffer to draw next; the other is on screen.
    back: usize,
    /// A number no other buffer of this process has had; the two buffers are
    /// `first_key` and `first_key + 1`.
    first_key: u64,
    size: UVec2,
    /// Where the frame goes on the screen: as large as fits, centred.
    window: Rect,
}

impl Display {
    /// Take over the screen for frames of `size` pixels.
    pub(crate) fn open(size: UVec2) -> Result<Self> {
        ensure!(size.x > 0 && size.y > 0, "a frame needs a size");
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

        let heap_mask = system_heap(&ion)?;
        let len = size.x as usize * size.y as usize * 4;
        let buffers = [
            Buffer::new(&ion, heap_mask, len)?,
            Buffer::new(&ion, heap_mask, len)?,
        ];
        let vsync = open_vsync(&disp)?;
        Ok(Self {
            disp,
            vsync,
            buffers,
            back: 0,
            first_key: NEXT_KEY.fetch_add(2, std::sync::atomic::Ordering::Relaxed),
            size,
            window: fit(size, screen),
        })
    }

    pub(crate) fn size(&self) -> UVec2 {
        self.size
    }

    /// A name for the back buffer that no other buffer has had, for
    /// `engine_soft::FrameBuffer::kept_as`: only this renderer writes these
    /// buffers, so it can leave alone the bands a buffer already holds.
    pub(crate) fn back_key(&self) -> u64 {
        self.first_key + self.back as u64
    }

    /// The pixels to draw the next frame into: rows of `size.x` pixels, four
    /// bytes each. Write-only memory in practice: reads are very slow, and
    /// what it holds is the frame before last.
    pub(crate) fn back_buffer(&mut self) -> &mut [u8] {
        self.buffers[self.back].pixels()
    }

    /// Show the back buffer and wait for the vsync that puts it on screen.
    /// Returns that vsync's time on the monotonic clock, or `None` when no
    /// vsync arrived in a tenth of a second (the television is off, say),
    /// so the caller can keep its own time.
    pub(crate) fn present(&mut self) -> Result<Option<Duration>> {
        self.show_back_buffer()?;
        let asked = monotonic_now();
        self.back = 1 - self.back;
        Ok(self.wait_for_vsync_after(asked))
    }

    /// Point the layer at the back buffer; the display engine switches to it
    /// at the next vsync.
    fn show_back_buffer(&mut self) -> Result<()> {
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
        info.screen_win = self.window;
        info.frame.fd = self.buffers[self.back].fd.as_raw_fd();
        info.frame.format = DISP_FORMAT_ABGR_8888;
        info.frame.size[0] = PlaneSize {
            width: self.size.x,
            height: self.size.y,
        };
        info.frame.align[0] = 4;
        info.frame.crop.width = (self.size.x as u64) << 32;
        info.frame.crop.height = (self.size.y as u64) << 32;
        info.frame.color_space = DISP_BT709;

        // Shadow protect makes the update land whole at one vsync.
        disp_call(&self.disp, DISP_SHADOW_PROTECT, [SCREEN, 1, 0])?;
        let pointer = &config as *const LayerConfig as c_ulong;
        let shown = disp_call(&self.disp, DISP_LAYER_SET_CONFIG2, [SCREEN, pointer, 1]);
        disp_call(&self.disp, DISP_SHADOW_PROTECT, [SCREEN, 0, 0])?;
        shown.context("the display rejected the frame")?;
        Ok(())
    }

    /// The time of the first vsync after `after`, both on the monotonic
    /// clock. Events queued from before are skipped.
    fn wait_for_vsync_after(&mut self, after: Duration) -> Option<Duration> {
        let mut message = [0u8; 2048];
        loop {
            let mut poll = libc::pollfd {
                fd: self.vsync.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one valid pollfd.
            if unsafe { libc::poll(&mut poll, 1, 100) } <= 0 {
                return None;
            }
            // SAFETY: `message` is writable for its length.
            let received = unsafe {
                libc::recv(
                    self.vsync.as_raw_fd(),
                    message.as_mut_ptr().cast(),
                    message.len(),
                    0,
                )
            };
            if received <= 0 {
                // A full socket buffer drops events (ENOBUFS); the next one
                // will do.
                continue;
            }
            if let Some(time) = vsync_time(&message[..received as usize]) {
                if time > after {
                    return Some(time);
                }
            }
        }
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        // Leave a black screen. The layer outlives the process, and the
        // game's last frame left standing looks like a game that has hung.
        self.back_buffer().fill(0);
        if self.show_back_buffer().is_ok() {
            self.wait_for_vsync_after(monotonic_now());
        }
        let _ = disp_call(&self.disp, DISP_VSYNC_EVENT_EN, [SCREEN, 0, 0]);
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

/// The largest rectangle of `screen` with the shape of `frame`, centred.
fn fit(frame: UVec2, screen: UVec2) -> Rect {
    let (frame_w, frame_h) = (frame.x as u64, frame.y as u64);
    let (screen_w, screen_h) = (screen.x as u64, screen.y as u64);
    let (width, height) = if frame_w * screen_h >= frame_h * screen_w {
        (screen_w, (frame_h * screen_w / frame_w).max(1))
    } else {
        ((frame_w * screen_h / frame_h).max(1), screen_h)
    };
    Rect {
        x: ((screen_w - width) / 2) as i32,
        y: ((screen_h - height) / 2) as i32,
        width: width as u32,
        height: height as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_fills_a_screen_of_its_shape() {
        let window = fit(uvec2(640, 360), uvec2(1920, 1080));
        assert_eq!(
            (window.x, window.y, window.width, window.height),
            (0, 0, 1920, 1080)
        );
    }

    #[test]
    fn other_shapes_are_centred_with_bars() {
        let narrow = fit(uvec2(320, 240), uvec2(1920, 1080));
        assert_eq!(
            (narrow.x, narrow.y, narrow.width, narrow.height),
            (240, 0, 1440, 1080)
        );
        let wide = fit(uvec2(640, 180), uvec2(1920, 1080));
        assert_eq!(
            (wide.x, wide.y, wide.width, wide.height),
            (0, 270, 1920, 540)
        );
    }

    #[test]
    fn the_vsync_time_is_read_from_a_uevent() {
        let event =
            b"change@/devices/platform/soc/disp\0ACTION=change\0VSYNC0=2338993130000\0SEQNUM=9\0";
        assert_eq!(
            vsync_time(event),
            Some(Duration::from_nanos(2_338_993_130_000))
        );
        assert_eq!(vsync_time(b"add@/devices/usb\0ACTION=add\0"), None);
    }
}
