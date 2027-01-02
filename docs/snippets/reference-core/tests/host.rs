//! Check callback order without a window or a device backend.

// ANCHOR: host-probe
use engine::host::{GameAdapter, HostAdapter, RuntimeBuilder};
use engine::{
    FrameContext, FramePacing, FrameTime, Game, HostEffect, InputBindings, RendererConfig, Result,
    SampledInputs, ViewportConfig,
};
use std::time::Duration;

struct Probe {
    steps: Vec<&'static str>,
}

impl Game for Probe {
    fn new(ctx: &mut FrameContext<'_>) -> Result<Self> {
        assert_eq!(ctx.dt, Duration::ZERO);
        Ok(Self { steps: vec!["new"] })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> Result<()> {
        assert_eq!(ctx.dt, Duration::from_millis(20));
        self.steps.push("frame");
        ctx.host_effects.push(match ctx.frame {
            0 => HostEffect::RequestGraphicsReset,
            1 => HostEffect::RequestQuit,
            _ => panic!("frame after quit"),
        });
        Ok(())
    }

    fn on_graphics_reset(&mut self, ctx: &mut FrameContext<'_>) -> Result<()> {
        assert_eq!(ctx.dt, Duration::ZERO);
        self.steps.push("reset");
        Ok(())
    }
}
// ANCHOR_END: host-probe

// ANCHOR: host-loop
#[test]
fn drive_probe() -> Result<()> {
    let config = Probe::config();
    let input = config.input.validate()?;
    let mut runtime = RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let mut renderer = runtime.take_renderer(RendererConfig {
        viewport: ViewportConfig {
            size: config.internal_resolution,
            projection: config.projection,
        },
        ..RendererConfig::default()
    })?;
    let mut audio = runtime.take_audio(config.audio)?;
    let pacing = FramePacing::Fixed { hz: 50 };
    let mut ctx = FrameContext {
        frame: 0,
        dt: Duration::ZERO,
        time: FrameTime::new_for_host(Duration::ZERO, Duration::ZERO, pacing),
        focused: true,
        available_heap_bytes: None,
        input: &SampledInputs::empty_for_host_config(&input),
        input_bindings: &mut InputBindings::for_host_config(&input),
        rumble: &mut engine::Rumble::default(),
        render_stats: engine::RenderStats::default(),
        assets: &mut assets,
        renderer: &mut renderer,
        audio: &mut audio,
        storage: &mut engine::Storage::default(),
        workers: &mut engine::Workers::default(),
        host_effects: &mut Vec::new(),
    };
    let mut game = GameAdapter::<Probe>::new(&mut ctx)?;
    assert!(ctx.host_effects.is_empty());

    for frame in 0..3 {
        ctx.frame = frame;
        ctx.dt = Duration::from_millis(20);
        let elapsed = ctx.dt * (frame as u32 + 1);
        ctx.time = FrameTime::new_for_host(elapsed, elapsed, pacing);

        ctx.assets.prepare()?;
        ctx.assets.prepare_renderer(ctx.renderer)?;
        ctx.assets.prepare_audio(ctx.audio)?;
        ctx.renderer.prepare()?;
        ctx.audio.prepare()?;
        ctx.workers.pump();
        game.frame(&mut ctx)?;

        assert_eq!(ctx.host_effects.len(), 1);
        match ctx.host_effects.pop().unwrap() {
            HostEffect::RequestGraphicsReset => {
                ctx.dt = Duration::ZERO;
                game.on_graphics_reset(&mut ctx)?;
                assert!(ctx.host_effects.is_empty());
            }
            HostEffect::RequestQuit => break,
            other => panic!("unexpected request: {other:?}"),
        }
    }
    assert_eq!(game.game().steps, ["new", "frame", "reset", "frame"]);
    assert!(ctx.workers.shutdown(Duration::from_secs(1)));
    Ok(())
}
// ANCHOR_END: host-loop
