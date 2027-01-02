//! Rules shared by the organization, timing and rewind guides.
//! Only read_frame needs a host. Tests advance the game without a window.

// ANCHOR: round-rules
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub tick: u64,
    pub coins: Vec<u32>,
    pub points: u32,
}

impl Moment {
    pub fn start() -> Self {
        Self {
            tick: 0,
            coins: vec![7, 9],
            points: 0,
        }
    }

    pub fn step(&mut self, right: bool, take: bool) -> Option<u32> {
        self.tick += 1;
        if !take {
            return None;
        }
        let target = if right { 9 } else { 7 };
        let index = self.coins.iter().position(|&coin| coin == target)?;
        self.points += 1;
        Some(self.coins.remove(index))
    }
}
// ANCHOR_END: round-rules

// ANCHOR: round-test
#[test]
fn one_point_per_coin() {
    let mut now = Moment::start();
    assert_eq!(now.step(false, true), Some(7));
    assert_eq!(now.step(false, true), None);
    assert_eq!(now.coins, [9]);
    assert_eq!((now.tick, now.points), (2, 1));
    assert_eq!(now.step(true, true), Some(9));
    assert!(now.coins.is_empty());
}
// ANCHOR_END: round-test

// ANCHOR: step-clock
use engine::{FrameContext, FramePacing};
use std::time::Duration;

#[derive(Default)]
pub struct Clock {
    credit: u128,
    pending: bool,
}

impl Clock {
    pub fn read_frame(&mut self, ctx: &FrameContext<'_>, now: &mut Moment) -> Option<u32> {
        let player = ctx.input.players().p1();
        self.advance(
            now,
            ctx.dt,
            ctx.time.pacing(),
            player.right().is_down(),
            player.a().pressed(),
        )
    }

    pub fn advance(
        &mut self,
        now: &mut Moment,
        dt: Duration,
        pacing: FramePacing,
        right: bool,
        pressed: bool,
    ) -> Option<u32> {
        self.pending |= pressed;
        let steps = match pacing {
            FramePacing::Fixed { hz: 60 } => 1,
            _ => {
                const ONE_STEP: u128 = 1_000_000_000;
                self.credit += dt.as_nanos() * 60;
                let due = self.credit / ONE_STEP;
                self.credit %= ONE_STEP;
                due.min(4)
            }
        };
        let mut pickup = None;
        for _ in 0..steps {
            let take = std::mem::take(&mut self.pending);
            if let Some(coin) = now.step(right, take) {
                pickup = Some(coin);
            }
        }
        pickup
    }
}
// ANCHOR_END: step-clock

// ANCHOR: step-test
#[test]
fn same_second_in_short_and_long_frames() {
    let mut results = Vec::new();
    for ms in [5, 20, 40] {
        let mut clock = Clock::default();
        let mut now = Moment::start();
        let mut pickups = Vec::new();
        for frame in 0..1000 / ms {
            if let Some(id) = clock.advance(
                &mut now,
                Duration::from_millis(ms),
                FramePacing::Variable,
                true,
                frame == 0,
            ) {
                pickups.push(id);
            }
        }
        assert_eq!(pickups, [9]);
        assert_eq!(now.tick, 60);
        results.push(now);
    }
    assert!(results.windows(2).all(|pair| pair[0] == pair[1]));
}
// ANCHOR_END: step-test

#[test]
fn press_survives_until_step_and_excess_time_is_dropped() {
    let mut clock = Clock::default();
    let mut now = Moment::start();
    let mut frame = |ms, right, pressed| {
        clock.advance(
            &mut now,
            Duration::from_millis(ms),
            FramePacing::Variable,
            right,
            pressed,
        )
    };
    assert_eq!(frame(5, false, true), None);
    assert_eq!(frame(35, true, false), Some(9));
    assert_eq!(frame(250, false, false), None);
    assert_eq!(frame(0, false, false), None);
    assert_eq!(now.tick, 6);
    assert_eq!(now.coins, [7]);
    clock.advance(
        &mut now,
        Duration::ZERO,
        FramePacing::Fixed { hz: 60 },
        false,
        false,
    );
    assert_eq!(now.tick, 7);
}

// ANCHOR: rewind-history
#[derive(Default)]
pub struct History {
    past: std::collections::VecDeque<Moment>,
}

impl History {
    pub fn remember(&mut self, now: &Moment) {
        if self.past.len() == 20 {
            self.past.pop_front();
        }
        self.past.push_back(now.clone());
    }

    pub fn rewind(&mut self, now: &mut Moment) -> bool {
        let Some(earlier) = self.past.pop_back() else {
            return false;
        };
        *now = earlier;
        true
    }
}
// ANCHOR_END: rewind-history

// ANCHOR: rewind-test
#[test]
fn restore_and_choose_again() {
    let mut history = History::default();
    let mut now = Moment::start();
    let saved = now.clone();
    history.remember(&now);
    assert_eq!(now.step(false, true), Some(7));
    let first = now.clone();
    assert!(history.rewind(&mut now));
    assert_eq!(now, saved);
    assert!(!history.rewind(&mut now));

    history.remember(&now);
    now.step(false, true);
    assert_eq!(now, first);
    now = saved.clone();
    history = History::default();
    assert!(!history.rewind(&mut now));
    assert_eq!(now.step(true, true), Some(9));
    assert_eq!(now.coins, [7]);
    assert_eq!((now.tick, now.points), (1, 1));
}
// ANCHOR_END: rewind-test
