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

#[test]
fn the_deadline_wins_a_tie() {
    let mut run = Run::new();
    run.taken = COINS.len() - 1;
    run.x = COINS[run.taken];
    run.elapsed = LIMIT - 0.25;

    run.advance(0.0, 0.25);
    assert!(run.lost());
    assert!(!run.won());
}

#[test]
fn finishing_before_the_deadline_keeps_the_win() {
    let mut run = Run::new();
    run.taken = COINS.len() - 1;
    run.x = COINS[run.taken];
    run.elapsed = LIMIT - 0.25;

    run.advance(0.0, 0.125);
    assert!(run.won());
    let time = run.tenths();

    run.advance(0.0, 0.25);
    assert_eq!(run.tenths(), time);
    assert!(!run.lost());
}

#[test]
fn following_the_hints_can_finish_the_route() {
    for seconds in [1.0 / 30.0, 1.0 / 60.0, 1.0 / 120.0, 0.25] {
        let mut run = Run::new();

        for _ in 0..4000 {
            if run.won() || run.lost() {
                break;
            }
            let direction = if COINS[run.taken] < run.x { -1.0 } else { 1.0 };
            run.advance(direction, seconds);
        }

        assert!(run.won(), "could not finish with steps of {seconds} s");
    }
}

#[test]
fn the_countdown_keeps_the_last_fraction_visible() {
    let mut run = Run::new();
    assert_eq!(run.seconds_left(), 25);

    run.elapsed = 6.25;
    assert_eq!(run.seconds_left(), 19);

    run.elapsed = 24.95;
    assert_eq!(run.seconds_left(), 1);
    assert_eq!(run.tenths(), 250);
    assert_eq!(time_text(run.tenths()), "25.0 s");
    assert!(!run.lost());

    run.elapsed = LIMIT;
    assert_eq!(run.seconds_left(), 0);
    assert!(run.lost());
}

#[test]
fn a_finish_is_rounded_up_to_a_whole_tenth() {
    let mut run = Run::new();
    run.taken = COINS.len();
    run.elapsed = 19.36;
    assert_eq!(run.tenths(), 194);
    assert_eq!(time_text(run.tenths()), "19.4 s");
}

#[test]
fn a_lower_time_is_better_and_a_tie_is_not() {
    assert!(faster(None, 200));
    assert!(faster(Some(200), 199));
    assert!(!faster(Some(200), 200));
    assert!(!faster(Some(200), 201));
}

#[test]
fn saved_times_have_a_known_size_and_range() {
    assert_eq!(read_time(&187u32.to_le_bytes()), Some(187));
    assert_eq!(read_time(&[]), None);
    assert_eq!(read_time(&[1, 2, 3]), None);
    assert_eq!(read_time(&0u32.to_le_bytes()), None);
    assert_eq!(read_time(&251u32.to_le_bytes()), None);
}

#[test]
fn a_loss_cannot_replace_a_record() {
    let mut storage = Storage::default();
    let mut record = Record::load(&storage);
    record.best = Some(180);

    let mut run = Run::new();
    run.elapsed = LIMIT;
    record.finish(&mut storage, run);

    assert_eq!(record.best, Some(180));
    assert!(record.request.is_none());
}

#[test]
fn a_record_waits_for_confirmation() -> anyhow::Result<()> {
    let (mut driver, mut storage) = engine::host::StorageDriver::start(
        Course::config().storage_id,
        Box::new(engine::MemoryStorage::new()),
    )?;
    assert!(driver.poll_load(&mut storage));

    let mut record = Record::load(&storage);
    let mut run = Run::new();
    run.taken = COINS.len();
    run.elapsed = 18.5;

    record.finish(&mut storage, run);
    assert_eq!(record.best, Some(185));
    assert_eq!(record.message, "Saving...");
    assert!(record.request.is_some());

    for _ in 0..3 {
        driver.pump(&mut storage, std::time::Duration::ZERO);
        record.poll(&storage);
    }

    assert_eq!(record.message, "Saved");
    assert!(record.request.is_none());
    assert_eq!(storage.get(BEST_KEY).and_then(read_time), Some(185));

    run.elapsed = 19.0;
    record.finish(&mut storage, run);
    assert_eq!(record.best, Some(185));
    assert!(record.request.is_none());
    Ok(())
}

#[test]
fn a_new_record_keeps_the_unreadable_one() -> anyhow::Result<()> {
    let backend = engine::MemoryStorage::with_entries([(BEST_KEY.to_owned(), vec![1, 2, 3])]);
    let (mut driver, mut storage) =
        engine::host::StorageDriver::start(Course::config().storage_id, Box::new(backend))?;
    assert!(driver.poll_load(&mut storage));

    let mut record = Record::load(&storage);
    assert!(record.writable);
    assert_eq!(record.best, None);
    assert_eq!(storage.get(BEST_KEY), Some(&[1, 2, 3][..]));

    let mut run = Run::new();
    run.taken = COINS.len();
    run.elapsed = 20.0;
    record.finish(&mut storage, run);

    assert_eq!(record.best, Some(200));
    assert_eq!(record.message, "Saving...");
    assert_eq!(storage.get("backup-best-time"), Some(&[1, 2, 3][..]));
    assert_eq!(storage.get(BEST_KEY).and_then(read_time), Some(200));

    for _ in 0..3 {
        driver.pump(&mut storage, std::time::Duration::ZERO);
        record.poll(&storage);
    }
    assert_eq!(record.message, "Saved");
    Ok(())
}

pub(super) fn with_game(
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

#[test]
fn a_confirmation_belongs_to_the_save_that_finished() -> anyhow::Result<()> {
    with_game(|game, ctx| {
        game.record.best = Some(185);
        game.record.message = "Saved";
        game.play(ctx)?;
        assert_eq!(game.record.message, "");

        game.record.message = "Saved";
        let mut loss = Run::new();
        loss.elapsed = LIMIT;
        game.result(ctx, loss)?;
        assert_eq!(game.record.message, "");

        game.record.message = "Session only";
        game.play(ctx)?;
        assert_eq!(game.record.message, "Session only");

        game.record.message = "Save failed";
        game.clear_saved(ctx)?;
        assert_eq!(game.record.message, "Save failed");
        Ok(())
    })
}

#[test]
fn a_result_can_restart_without_losing_the_best_time() -> anyhow::Result<()> {
    with_game(|game, ctx| {
        game.play(ctx)?;

        let mut win = Run::new();
        win.taken = COINS.len();
        win.elapsed = 19.5;
        game.result(ctx, win)?;

        assert!(matches!(&game.screen, Screen::Menu(_)));
        assert_eq!(game.record.best, Some(195));

        game.play(ctx)?;
        let mut loss = Run::new();
        loss.taken = 3;
        loss.elapsed = LIMIT;
        game.result(ctx, loss)?;

        assert!(matches!(&game.screen, Screen::Menu(_)));
        assert_eq!(game.record.best, Some(195));

        game.play(ctx)?;
        match &game.screen {
            Screen::Playing(level, _) => {
                assert_eq!(level.run.taken, 0);
                assert_eq!(level.run.elapsed, 0.0);
            }
            Screen::Menu(_) => anyhow::bail!("Expected a new round"),
        }
        Ok(())
    })
}
