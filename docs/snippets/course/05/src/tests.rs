use super::*;

#[test]
fn a_coin_needs_overlap_on_either_side() {
    assert!(touching(100.0, 100.0));
    assert!(touching(100.0, 147.0));
    assert!(touching(100.0, 53.0));
    assert!(!touching(100.0, 148.0));
    assert!(!touching(100.0, 52.0));
}

#[test]
fn standing_still_does_not_collect_the_next_coin() {
    let mut run = Run::new();
    run.x = COINS[0];
    run.advance(0.0, 0.01);
    assert_eq!(run.taken, 1);

    for _ in 0..20 {
        run.advance(0.0, 0.01);
    }
    assert_eq!(run.taken, 1);
}

#[test]
fn the_last_coin_ends_the_round() {
    let mut run = Run::new();
    for &coin in COINS {
        assert!(!run.won());
        run.x = coin;
        run.advance(0.0, 0.01);
    }

    assert!(run.won());
    assert_eq!(run.taken, COINS.len());

    let final_x = run.x;
    run.advance(-1.0, 0.25);
    assert_eq!(run.x, final_x);
    assert_eq!(run.taken, COINS.len());
}

#[test]
fn the_character_stays_inside_the_level() {
    assert_eq!(move_x(65.0, -1.0, 0.25, WIDTH), 64.0);
    assert_eq!(move_x(WIDTH - 65.0, 1.0, 0.25, WIDTH), WIDTH - 64.0);
}

#[test]
fn camera_stops_at_both_ends() {
    assert_eq!(camera_left(96.0), 0.0);
    assert_eq!(camera_left(320.0), 0.0);
    assert_eq!(camera_left(1000.0), 680.0);
    assert_eq!(camera_left(WIDTH - 64.0), WIDTH - 640.0);
}

fn with_game(
    check: impl FnOnce(&mut Course, &mut FrameContext<'_>) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let config = Course::config();
    let validated = config.input.validate()?;
    let input = engine::SampledInputs::empty_for_host_config(&validated);
    let mut bindings = InputBindings::for_host_config(&validated);

    let mut runtime = engine::host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let _channels = assets.load_channels();

    let mut renderer = runtime.take_renderer(engine::RendererConfig {
        viewport: ViewportConfig {
            size: config.internal_resolution,
            projection: config.projection,
        },
        ..engine::RendererConfig::default()
    })?;
    let mut audio = runtime.take_audio(config.audio)?;
    let mut storage = Storage::default();
    let mut rumble = Rumble::default();
    let mut workers = Workers::default();
    let mut effects = Vec::new();

    let mut ctx = FrameContext {
        frame: 0,
        dt: std::time::Duration::ZERO,
        time: FrameTime::default(),
        focused: true,
        available_heap_bytes: None,
        input: &input,
        input_bindings: &mut bindings,
        rumble: &mut rumble,
        render_stats: engine::RenderStats::default(),
        assets: &mut assets,
        renderer: &mut renderer,
        audio: &mut audio,
        storage: &mut storage,
        workers: &mut workers,
        host_effects: &mut effects,
    };

    let mut game = Course::new(&mut ctx)?;
    check(&mut game, &mut ctx)
}

#[test]
fn starting_again_makes_a_fresh_level() -> anyhow::Result<()> {
    with_game(|game, ctx| {
        let portrait = match &game.screen {
            Screen::Menu(menu) => menu.picture,
            Screen::Playing(..) => anyhow::bail!("Expected the title"),
        };
        game.play(ctx)?;
        assert!(ctx.renderer.image_status(portrait).is_err());

        let (image, coin, music) = match &mut game.screen {
            Screen::Playing(level, music) => {
                level.run.taken = 1;
                (level.walker.image, level.art.coin, *music)
            }
            Screen::Menu(_) => anyhow::bail!("Expected a playing screen"),
        };

        game.show_menu(ctx, "Collect the coins")?;
        assert!(matches!(&game.screen, Screen::Menu(_)));
        assert!(ctx.renderer.image_status(image).is_err());
        assert!(ctx.renderer.image_status(coin).is_err());
        assert!(ctx.audio.sound_status(music).is_err());

        assert!(ctx.renderer.font_status(game.font).is_ok());
        assert!(ctx.audio.sound_status(game.ping).is_ok());

        game.play(ctx)?;
        match &game.screen {
            Screen::Playing(level, _) => {
                assert_eq!(level.run.taken, 0);
                assert_eq!(level.run.x, 96.0);
                assert!(!level.started);
            }
            Screen::Menu(_) => anyhow::bail!("Expected a fresh level"),
        }
        Ok(())
    })
}
