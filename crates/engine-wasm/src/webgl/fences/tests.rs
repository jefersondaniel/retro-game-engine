//! `Fences` driven by a fake GPU that finishes each submission a set number
//! of ticks after it, and counts the WebGL calls it is asked for.

use std::cell::Cell;
use std::rc::Rc;

use super::{FenceCalls, Fences, MOST_PENDING_FENCES, QUIET_FENCE_INTERVAL};

#[derive(Default)]
struct FakeGpu {
    /// The serial of the last submission made: a new fence follows it.
    submitted: Cell<u64>,
    /// Every submission up to this one is finished.
    finished_through: Cell<u64>,
    fences_made: Cell<u32>,
    polls: Cell<u32>,
    deletes: Cell<u32>,
}

impl FakeGpu {
    fn calls(&self) -> u32 {
        self.fences_made.get() + self.polls.get() + self.deletes.get()
    }
}

struct FakeFence {
    covers: u64,
}

impl FenceCalls for Rc<FakeGpu> {
    type Fence = FakeFence;

    fn make_fence(&self) -> Option<FakeFence> {
        self.fences_made.set(self.fences_made.get() + 1);
        Some(FakeFence {
            covers: self.submitted.get(),
        })
    }

    fn has_signalled(&self, fence: &FakeFence) -> bool {
        self.polls.set(self.polls.get() + 1);
        fence.covers <= self.finished_through.get()
    }

    fn delete_fence(&self, _fence: FakeFence) {
        self.deletes.set(self.deletes.get() + 1);
    }
}

/// Ticks of a host: each polls, then may place texels, then submits. The
/// GPU finishes submission `s` by the start of tick `s + lag`.
struct Run {
    gpu: Rc<FakeGpu>,
    fences: Fences<Rc<FakeGpu>>,
    lag: u64,
    tick: u64,
    placements: u64,
    /// The newest serial reported finished, and the tick it was reported at,
    /// for each serial it covers.
    reported: Option<u64>,
    learned_at: Vec<Option<u64>>,
}

impl Run {
    fn new(lag: u64) -> Self {
        let gpu = Rc::new(FakeGpu::default());
        Self {
            fences: Fences::new(Some(gpu.clone())),
            gpu,
            lag,
            tick: 0,
            placements: 0,
            reported: None,
            learned_at: vec![None],
        }
    }

    /// One tick; `places` says whether its frame places texels.
    fn tick(&mut self, places: bool) {
        self.tick += 1;
        let finished = self.tick.saturating_sub(self.lag);
        self.gpu
            .finished_through
            .set(self.gpu.finished_through.get().max(finished));
        self.poll();
        if places {
            self.placements += 1;
        }
        self.gpu.submitted.set(self.tick);
        self.learned_at.push(None);
        self.fences.after_submission(self.tick, self.placements);
    }

    fn poll(&mut self) {
        if let Some(serial) = self.fences.poll() {
            assert!(
                serial <= self.gpu.finished_through.get(),
                "reported {serial} before the GPU finished it"
            );
            assert!(self.reported.is_none_or(|known| serial > known));
            let from = self.reported.map_or(1, |known| known + 1);
            for covered in from..=serial {
                self.learned_at[covered as usize] = Some(self.tick);
            }
            self.reported = Some(serial);
        }
    }

    /// The tick at which a fence after every submission would report `serial`.
    fn learned_with_a_fence_each_frame(&self, serial: u64) -> u64 {
        serial + self.lag
    }
}

/// Whether tick `tick` places texels, in a pattern of bursts and quiet
/// spells of varied lengths.
fn places(tick: u64) -> bool {
    let phase = tick % 97;
    phase < 6 || (40..43).contains(&phase) || phase == 60 || phase == 71
}

#[test]
fn steady_frames_make_a_quarter_of_a_call_each_and_placing_frames_as_many_as_before() {
    const FRAMES: u64 = 1600;
    let mut steady = Run::new(2);
    for _ in 0..FRAMES {
        steady.tick(false);
    }
    // One fence, two polls (one before it signals) and one delete per
    // interval.
    assert_eq!(
        u64::from(steady.gpu.calls()),
        FRAMES / u64::from(QUIET_FENCE_INTERVAL) * 4
    );
    assert!(f64::from(steady.gpu.calls()) / FRAMES as f64 <= 0.25);

    let mut placing = Run::new(2);
    for _ in 0..FRAMES {
        placing.tick(true);
    }
    // A fence each frame, its poll and delete, and a poll of the newer one
    // that hasn't signalled yet: what every frame cost before.
    let per_frame = f64::from(placing.gpu.calls()) / FRAMES as f64;
    assert!((3.9..=4.0).contains(&per_frame), "{per_frame}");
}

#[test]
fn a_frame_that_placed_texels_is_learned_as_soon_as_with_a_fence_each_frame() {
    for lag in 1..=3 {
        let mut run = Run::new(lag);
        for _ in 0..1000 {
            run.tick(places(run.tick + 1));
        }
        for serial in 1..=1000 - lag {
            if places(serial) {
                assert_eq!(
                    run.learned_at[serial as usize],
                    Some(run.learned_with_a_fence_each_frame(serial)),
                    "lag {lag}, serial {serial}"
                );
            }
        }
    }
}

#[test]
fn a_page_last_drawn_in_a_quiet_frame_is_seen_idle_within_the_interval() {
    // A page a submission sampled is idle to a placement once that
    // submission is reported finished.
    for lag in 1..=3 {
        let mut run = Run::new(lag);
        for _ in 0..1000 {
            run.tick(places(run.tick + 1));
        }
        let bound = u64::from(QUIET_FENCE_INTERVAL) - 1;
        let mut latest = 0;
        for serial in 1..=1000 - lag - bound {
            let learned = run.learned_at[serial as usize].expect("learned");
            let late = learned - run.learned_with_a_fence_each_frame(serial);
            assert!(late <= bound, "lag {lag}, serial {serial}: {late} late");
            latest = latest.max(late);
        }
        assert_eq!(latest, bound, "quiet spells reach the bound");
    }
}

#[test]
fn completion_is_never_reported_before_the_gpu_finished() {
    // A GPU whose progress varies from tick to tick, and stalls: it is set
    // here, and `Run::tick` leaves it.
    let mut run = Run::new(u64::MAX);
    let mut random = 0x2545_f491_u64;
    for _ in 0..5000 {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        let tick = run.tick + 1;
        let behind = random % 24;
        let finished = tick.saturating_sub(behind + 1);
        run.gpu
            .finished_through
            .set(run.gpu.finished_through.get().max(finished));
        // `Run::poll` checks every report against the GPU's progress.
        run.tick(random.is_multiple_of(5));
    }
    assert!(run.reported.is_some());
}

#[test]
fn a_later_fence_covers_the_submissions_skipped_before_it() {
    let mut run = Run::new(u64::MAX);
    let interval = u64::from(QUIET_FENCE_INTERVAL);
    for _ in 0..interval + 4 {
        run.tick(false);
    }
    // Fences follow submissions 1 and 1 + interval.
    assert_eq!(run.gpu.fences_made.get(), 2);
    run.gpu.finished_through.set(interval);
    assert_eq!(
        run.fences.poll(),
        Some(1),
        "the second fence hasn't signalled"
    );
    run.gpu.finished_through.set(interval + 3);
    assert_eq!(run.fences.poll(), Some(interval + 1));
    assert_eq!(run.fences.poll(), None);
    assert_eq!(run.gpu.deletes.get(), 2);
}

#[test]
fn while_the_gpu_falls_behind_a_due_fence_waits_for_room() {
    let mut run = Run::new(u64::MAX);
    for _ in 0..10 {
        run.tick(true);
    }
    assert_eq!(run.gpu.fences_made.get() as usize, MOST_PENDING_FENCES);
    run.gpu.finished_through.set(10);
    run.poll();
    assert_eq!(run.reported, Some(MOST_PENDING_FENCES as u64));
    // Nothing is placed now, but the placements of the frames no fence
    // followed still want one.
    run.tick(false);
    assert_eq!(run.gpu.fences_made.get() as usize, MOST_PENDING_FENCES + 1);
    run.gpu.finished_through.set(11);
    run.poll();
    assert_eq!(run.reported, Some(11));
}

#[test]
fn a_lost_context_forgets_its_fences_without_a_call_in_every_state() {
    let interval = u64::from(QUIET_FENCE_INTERVAL);
    // Nothing pending, a quiet fence pending, the most pending with a fence
    // due, and a placement since the last fence.
    let states: [&dyn Fn(&mut Run); 4] = [
        &|run| {
            for _ in 0..3 {
                run.tick(false);
            }
        },
        &|run| {
            run.lag = u64::MAX;
            run.tick(false);
        },
        &|run| {
            run.lag = u64::MAX;
            for _ in 0..8 {
                run.tick(true);
            }
        },
        &|run| {
            for _ in 0..4 {
                run.tick(false);
            }
            run.lag = u64::MAX;
            run.tick(true);
        },
    ];
    for (state, reach) in states.iter().enumerate() {
        let mut run = Run::new(1);
        reach(&mut run);
        let calls = run.gpu.calls();
        run.fences.forget_all();
        assert_eq!(run.gpu.calls(), calls, "state {state}: no call");
        // The old context's fences are never asked about again, however far
        // its GPU got.
        run.gpu.finished_through.set(u64::MAX);
        assert_eq!(run.fences.poll(), None, "state {state}");
        assert_eq!(run.gpu.calls(), calls, "state {state}");
        // The new context's first submission is fenced, and then the quiet
        // interval runs from it.
        let made = run.gpu.fences_made.get();
        run.lag = 1;
        run.reported = None;
        run.tick(false);
        assert_eq!(run.gpu.fences_made.get(), made + 1, "state {state}");
        for _ in 1..interval {
            run.tick(false);
        }
        assert_eq!(run.gpu.fences_made.get(), made + 1, "state {state}");
        run.tick(false);
        assert_eq!(run.gpu.fences_made.get(), made + 2, "state {state}");
    }
}

#[test]
fn without_webgl_2_nothing_is_fenced_or_reported() {
    let mut fences: Fences<Rc<FakeGpu>> = Fences::new(None);
    for serial in 1..100 {
        fences.after_submission(serial, serial);
        assert_eq!(fences.poll(), None);
    }
}
