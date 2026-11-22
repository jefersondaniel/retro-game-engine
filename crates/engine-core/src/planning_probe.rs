//! Time spent in the parts of rebuilding a layer run, for measuring tools
//! (`tools/frame-planning-bench`). Not an API.
//!
//! Like the frame-stage recorder (ADR 0066), it costs nothing unless
//! compiled in: without the `planning-probes` feature, `measure` only calls
//! its closure, and reads no clock. With it, each call reads the clock twice
//! and adds the time between to its part's total on this thread, which
//! `take_totals` returns and resets. Only whole steps of a run are measured,
//! never single items, so the clock's own cost stays small beside them.
//!
//! A browser (`wasm32-unknown-unknown`) has no clock `std` can read:
//! `Instant::now` panics there. On that target the feature compiles nothing
//! in, as if it were off, so no build can turn it on by accident; WASI
//! (`wasm32-wasip1`, the benchmark under Node) has a clock and measures.

/// A part of rebuilding a layer run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbePart {
    /// Extracting a run: its items to primitives, text layout included, or,
    /// where a run is batched as it is extracted, to vertices.
    Extraction,
    /// Laying out and emitting a text item's glyphs, inside extraction.
    TextLayout,
    /// Deciding whether a layer bakes its transform, inside extraction.
    LayerScan,
    /// Batching a list of primitives and writing their vertices, apart from
    /// extraction.
    Batching,
    /// Placing a rebuilt run in the frame: its geometry and batches.
    Placement,
}

/// How many parts there are.
pub const PROBE_PARTS: usize = 5;

impl ProbePart {
    pub const ALL: [ProbePart; PROBE_PARTS] = [
        ProbePart::Extraction,
        ProbePart::TextLayout,
        ProbePart::LayerScan,
        ProbePart::Batching,
        ProbePart::Placement,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ProbePart::Extraction => "extraction",
            ProbePart::TextLayout => "text layout",
            ProbePart::LayerScan => "layer scan",
            ProbePart::Batching => "batching",
            ProbePart::Placement => "placement",
        }
    }
}

/// Nanoseconds spent in each part, in `ProbePart::ALL`'s order, and how
/// many times each was measured.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProbeTotals {
    pub nanoseconds: [u64; PROBE_PARTS],
    pub calls: [u32; PROBE_PARTS],
}

/// Whether this build measures anything.
pub const PROBES_COMPILED_IN: bool = cfg!(all(
    feature = "planning-probes",
    not(all(target_arch = "wasm32", target_os = "unknown"))
));

#[cfg(all(
    feature = "planning-probes",
    not(all(target_arch = "wasm32", target_os = "unknown"))
))]
thread_local! {
    static TOTALS: std::cell::Cell<ProbeTotals> = const {
        std::cell::Cell::new(ProbeTotals {
            nanoseconds: [0; PROBE_PARTS],
            calls: [0; PROBE_PARTS],
        })
    };
}

/// Run `work`, adding its time to `part`'s total when probes are compiled in.
#[cfg(all(
    feature = "planning-probes",
    not(all(target_arch = "wasm32", target_os = "unknown"))
))]
pub fn measure<R>(part: ProbePart, work: impl FnOnce() -> R) -> R {
    let start = std::time::Instant::now();
    let result = work();
    let elapsed = start.elapsed().as_nanos() as u64;
    TOTALS.with(|totals| {
        let mut sum = totals.get();
        sum.nanoseconds[part as usize] += elapsed;
        sum.calls[part as usize] += 1;
        totals.set(sum);
    });
    result
}

/// Run `work`; probes are not compiled in.
#[cfg(not(all(
    feature = "planning-probes",
    not(all(target_arch = "wasm32", target_os = "unknown"))
)))]
#[inline(always)]
pub fn measure<R>(_part: ProbePart, work: impl FnOnce() -> R) -> R {
    work()
}

/// This thread's totals since the last call, which start again from zero.
pub fn take_totals() -> ProbeTotals {
    #[cfg(all(
        feature = "planning-probes",
        not(all(target_arch = "wasm32", target_os = "unknown"))
    ))]
    {
        TOTALS.with(|totals| totals.replace(ProbeTotals::default()))
    }
    #[cfg(not(all(
        feature = "planning-probes",
        not(all(target_arch = "wasm32", target_os = "unknown"))
    )))]
    {
        ProbeTotals::default()
    }
}
