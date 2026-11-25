//! Frame timings printed to standard error, for measuring on the device.
//!
//! Off unless `ENGINE_SUNXI_STATS` is set, to a number of frames between
//! reports (or to anything else for 300). Each report gives the mean and the
//! worst milliseconds of the frame's stages over those frames, how the
//! renderer's time divided, and how many frames missed a vsync.

use std::time::Duration;

use engine_soft::FrameReport;

const STAGES: [&str; 4] = ["game", "audio", "draw", "show+wait"];
/// A frame that took more than this was shown a refresh late at 60 Hz.
const LATE: Duration = Duration::from_millis(25);

pub(crate) struct Stats {
    every: u32,
    frames: u32,
    total: [Duration; 4],
    worst: [Duration; 4],
    /// Game, audio and draw together: the work a frame did.
    worst_work: Duration,
    late: u32,
    phases: [u64; 5],
    quads: u64,
    /// Meshes drawn, and the triangles and rectangles they were drawn as.
    meshes: u64,
    mesh_parts: u64,
    slow_parts: u64,
    pixels: u64,
    /// The same pixels by the loops that drew them (`engine_soft::Census`).
    kinds: Vec<(&'static str, &'static str, u64)>,
    kept_bands: u64,
    bands: u64,
}

impl Stats {
    pub(crate) fn from_environment() -> Option<Self> {
        let value = std::env::var("ENGINE_SUNXI_STATS").ok()?;
        Some(Self::every(
            value.parse().ok().filter(|&every| every > 0).unwrap_or(300),
        ))
    }

    fn every(every: u32) -> Self {
        Self {
            every,
            frames: 0,
            total: [Duration::ZERO; 4],
            worst: [Duration::ZERO; 4],
            worst_work: Duration::ZERO,
            late: 0,
            phases: [0; 5],
            quads: 0,
            meshes: 0,
            mesh_parts: 0,
            slow_parts: 0,
            pixels: 0,
            kinds: Vec::new(),
            kept_bands: 0,
            bands: 0,
        }
    }

    pub(crate) fn frame(
        &mut self,
        stages: [Duration; 4],
        dt: Duration,
        report: &FrameReport,
        underruns: u32,
    ) {
        for (index, stage) in stages.into_iter().enumerate() {
            self.total[index] += stage;
            self.worst[index] = self.worst[index].max(stage);
        }
        self.worst_work = self.worst_work.max(stages[0] + stages[1] + stages[2]);
        self.late += (dt > LATE) as u32;
        let p = report.phases;
        for (sum, part) in self
            .phases
            .iter_mut()
            .zip([p.extract, p.setup, p.erase, p.draw, p.write])
        {
            *sum += part as u64;
        }
        self.quads += report.stats.primitive_counts.quads as u64;
        self.meshes += report.drawn_meshes as u64;
        self.mesh_parts += report.mesh_triangles as u64;
        self.slow_parts += report.mesh_triangles_from_corners as u64;
        self.pixels += report.pixels;
        for (colour, read, pixels) in report.census.kinds() {
            match self
                .kinds
                .iter_mut()
                .find(|kind| (kind.0, kind.1) == (colour, read))
            {
                Some(kind) => kind.2 += pixels,
                None => self.kinds.push((colour, read, pixels)),
            }
        }
        self.kept_bands += report.kept_bands as u64;
        self.bands += report.bands as u64;
        self.frames += 1;
        if self.frames < self.every {
            return;
        }

        let frames = self.frames as f64;
        let ms = |duration: Duration| duration.as_secs_f64() * 1000.0;
        let mut line = format!("{} frames, {} late:", self.frames, self.late);
        for (index, name) in STAGES.iter().enumerate() {
            line += &format!(
                " {name} {:.2} (worst {:.2})",
                ms(self.total[index]) / frames,
                ms(self.worst[index])
            );
        }
        let [extract, setup, erase, draw, write] =
            self.phases.map(|sum| sum as f64 / frames / 1000.0);
        eprintln!(
            "{line} ms | worst work {:.2} ms | draw: extract {extract:.2} setup {setup:.2} \
             erase {erase:.2} blend {draw:.2} write {write:.2} | {:.0} quads, {:.1} meshes in \
             {:.0} parts ({:.1} from their corners), {:.0} px a frame, {:.0}% of bands kept | \
             {underruns} audio underruns",
            ms(self.worst_work),
            self.quads as f64 / frames,
            self.meshes as f64 / frames,
            self.mesh_parts as f64 / frames,
            self.slow_parts as f64 / frames,
            self.pixels as f64 / frames,
            self.kept_bands as f64 * 100.0 / self.bands.max(1) as f64,
        );
        // What the frames were made of, largest first, in thousands of
        // pixels a frame.
        self.kinds.sort_by_key(|kind| std::cmp::Reverse(kind.2));
        let kinds: Vec<String> = self
            .kinds
            .iter()
            .map(|(colour, read, pixels)| {
                format!("{colour} {read} {:.0}k", *pixels as f64 / frames / 1000.0)
            })
            .collect();
        eprintln!("  pixels a frame: {}", kinds.join(", "));
        *self = Self::every(self.every);
    }
}
