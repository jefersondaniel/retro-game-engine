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
