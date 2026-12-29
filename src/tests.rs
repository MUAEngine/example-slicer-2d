// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! The rules, tested without opening a window.

use mua_math::Vec2;

use crate::draw;
use crate::game::{segment_hits_circle, Event, Kind, Over, Target, World, HEIGHT, LIVES, WIDTH};

const STEP: f32 = 1.0 / 60.0;

/// A world with one fruit sitting still in the middle, and nothing else.
fn one_fruit() -> World {
    let mut world = World::new(1);
    world.targets.clear();
    world.targets.push(Target {
        position: Vec2::new(640.0, 360.0),
        velocity: Vec2::new(0.0, 0.0),
        radius: 40.0,
        angle: 0.0,
        spin: 0.0,
        kind: Kind::Fruit,
        colour: 0,
        sliced: None,
    });
    world
}

/// Swings the blade from `from` to `to` and runs one frame.
fn swing(world: &mut World, from: Vec2, to: Vec2) {
    world.blade.push(from, true);
    world.blade.push(to, true);
    world.update(STEP);
}

#[test]
fn a_swing_through_a_fruit_slices_it() {
    let mut world = one_fruit();
    swing(&mut world, Vec2::new(500.0, 360.0), Vec2::new(800.0, 360.0));

    assert!(world.targets[0].is_sliced());
    assert_eq!(world.score, 10);
    assert!(world.events.iter().any(|e| matches!(e, Event::Slice(..))));
}

#[test]
fn a_swing_that_misses_does_nothing() {
    let mut world = one_fruit();
    swing(&mut world, Vec2::new(500.0, 100.0), Vec2::new(800.0, 100.0));

    assert!(!world.targets[0].is_sliced());
    assert_eq!(world.score, 0);
}

#[test]
fn a_fast_swing_that_steps_over_a_fruit_still_cuts_it() {
    // The bug a point-in-circle test has: between two frames the pointer
    // jumps further than the fruit is wide, so the fruit is never under it
    // and the game feels like it is ignoring you.
    let mut world = one_fruit();
    swing(&mut world, Vec2::new(200.0, 360.0), Vec2::new(1100.0, 360.0));
    assert!(world.targets[0].is_sliced(), "a 900-unit jump stepped over a 40-unit fruit");
}

#[test]
fn a_resting_pointer_is_not_a_blade() {
    // Otherwise parking the cursor where fruit will arrive plays the game for
    // you.
    let mut world = one_fruit();
    for _ in 0..30 {
        world.blade.push(Vec2::new(640.0, 360.0), true);
        world.update(STEP);
    }
    assert!(!world.targets[0].is_sliced());
    assert_eq!(world.score, 0);
}

#[test]
fn a_fruit_is_not_cut_twice() {
    let mut world = one_fruit();
    swing(&mut world, Vec2::new(500.0, 360.0), Vec2::new(800.0, 360.0));
    let after_first = world.score;
    swing(&mut world, Vec2::new(800.0, 360.0), Vec2::new(500.0, 360.0));
    assert_eq!(world.score, after_first, "the same fruit paid twice");
}

#[test]
fn lifting_the_button_starts_a_new_stroke() {
    // Without this the blade cuts along the line from wherever it was
    // released to wherever it is pressed next, slicing everything between.
    let mut world = one_fruit();
    world.blade.push(Vec2::new(100.0, 360.0), true);
    world.blade.push(Vec2::new(200.0, 360.0), false);
    world.blade.push(Vec2::new(1200.0, 360.0), true);
    world.update(STEP);
    assert!(!world.targets[0].is_sliced(), "a release-and-press cut across the screen");
}

#[test]
fn slicing_several_in_one_swing_pays_a_combo() {
    let mut world = World::new(1);
    world.targets.clear();
    for x in [400.0_f32, 640.0, 880.0] {
        world.targets.push(Target {
            position: Vec2::new(x, 360.0),
            velocity: Vec2::ZERO,
            radius: 40.0,
            angle: 0.0,
            spin: 0.0,
            kind: Kind::Fruit,
            colour: 0,
            sliced: None,
        });
    }
    swing(&mut world, Vec2::new(200.0, 360.0), Vec2::new(1100.0, 360.0));

    assert_eq!(world.combo, 3);
    // Three fruit at ten, plus two bonus at five.
    assert_eq!(world.score, 40);
    assert!(world.events.iter().any(|e| matches!(e, Event::Combo(3))));
}

#[test]
fn a_combo_ends_when_the_swing_does() {
    let mut world = one_fruit();
    swing(&mut world, Vec2::new(500.0, 360.0), Vec2::new(800.0, 360.0));
    assert_eq!(world.combo, 1);

    world.blade.push(Vec2::new(800.0, 360.0), false);
    world.update(STEP);
    assert_eq!(world.combo, 0, "a new swing starts a new combo");
}

#[test]
fn cutting_a_bomb_ends_the_game() {
    let mut world = one_fruit();
    world.targets[0].kind = Kind::Bomb;
    swing(&mut world, Vec2::new(500.0, 360.0), Vec2::new(800.0, 360.0));

    assert_eq!(world.over, Some(Over::Bomb));
    assert!(world.events.iter().any(|e| matches!(e, Event::Boom(_))));
}

#[test]
fn a_bomb_is_worth_no_points() {
    let mut world = one_fruit();
    world.targets[0].kind = Kind::Bomb;
    swing(&mut world, Vec2::new(500.0, 360.0), Vec2::new(800.0, 360.0));
    assert_eq!(world.score, 0);
}

#[test]
fn a_fruit_that_falls_past_costs_a_life() {
    let mut world = one_fruit();
    world.targets[0].position = Vec2::new(640.0, 10.0);
    world.targets[0].velocity = Vec2::new(0.0, -400.0);

    for _ in 0..30 {
        world.update(STEP);
    }
    assert_eq!(world.lives, LIVES - 1);
    assert!(world.events.iter().any(|e| matches!(e, Event::Missed)) || world.lives < LIVES);
}

#[test]
fn a_bomb_that_falls_past_costs_nothing() {
    // Letting a bomb go is the correct play, and punishing it would make the
    // game unwinnable.
    let mut world = one_fruit();
    world.targets[0].kind = Kind::Bomb;
    world.targets[0].position = Vec2::new(640.0, 10.0);
    world.targets[0].velocity = Vec2::new(0.0, -400.0);

    for _ in 0..30 {
        world.update(STEP);
    }
    assert_eq!(world.lives, LIVES);
}

#[test]
fn a_sliced_fruit_that_falls_past_costs_nothing() {
    let mut world = one_fruit();
    world.targets[0].position = Vec2::new(640.0, 60.0);
    swing(&mut world, Vec2::new(400.0, 60.0), Vec2::new(900.0, 60.0));
    for _ in 0..60 {
        world.update(STEP);
    }
    assert_eq!(world.lives, LIVES, "it was cut, so it was not missed");
}

#[test]
fn three_misses_end_the_game() {
    let mut world = World::new(1);
    world.targets.clear();
    for _ in 0..LIVES {
        world.targets.push(Target {
            position: Vec2::new(640.0, 10.0),
            velocity: Vec2::new(0.0, -400.0),
            radius: 40.0,
            angle: 0.0,
            spin: 0.0,
            kind: Kind::Fruit,
            colour: 0,
            sliced: None,
        });
    }
    for _ in 0..30 {
        world.update(STEP);
    }
    assert_eq!(world.lives, 0);
    assert_eq!(world.over, Some(Over::Missed));
}

#[test]
fn a_rising_fruit_below_the_edge_is_not_a_miss() {
    // Every throw starts below the bottom of the screen. Counting that as
    // missed would end the game on the first throw.
    let mut world = World::new(1);
    world.targets.clear();
    world.targets.push(Target {
        position: Vec2::new(640.0, -60.0),
        velocity: Vec2::new(0.0, 900.0),
        radius: 40.0,
        angle: 0.0,
        spin: 0.0,
        kind: Kind::Fruit,
        colour: 0,
        sliced: None,
    });
    world.update(STEP);
    assert_eq!(world.lives, LIVES);
    assert_eq!(world.targets.len(), 1, "and it was not removed");
}

#[test]
fn throws_arc_back_into_the_play_area() {
    // A throw that leaves the top of the screen is a fruit nobody could have
    // cut, and it still costs a life on the way down.
    let mut world = World::new(7);
    let mut peaks: Vec<f32> = Vec::new();
    for _ in 0..(60 * 20) {
        world.update(STEP);
        world.lives = LIVES; // keep it alive long enough to sample throws
        world.over = None;
        for target in &world.targets {
            if target.velocity.y.abs() < 20.0 {
                peaks.push(target.position.y);
            }
        }
    }
    assert!(!peaks.is_empty(), "nothing was thrown in twenty seconds");
    assert!(
        peaks.iter().all(|y| *y < HEIGHT),
        "a throw peaked above the screen: {:?}",
        peaks.iter().copied().fold(0.0_f32, f32::max)
    );
}

#[test]
fn the_game_gets_faster_and_then_stops_getting_faster() {
    // A difficulty curve that never flattens is a wall, not a curve.
    let mut early = World::new(3);
    for _ in 0..60 {
        early.update(STEP);
    }
    let mut late = World::new(3);
    for _ in 0..(60 * 120) {
        late.update(STEP);
        late.lives = LIVES;
        late.over = None;
    }
    let count_over = |world: &mut World, seconds: u32| {
        let before = world.score;
        let mut thrown = 0;
        for _ in 0..(60 * seconds) {
            let had = world.targets.len();
            world.update(STEP);
            world.lives = LIVES;
            world.over = None;
            if world.targets.len() > had {
                thrown += 1;
            }
        }
        let _ = before;
        thrown
    };
    let early_throws = count_over(&mut early, 10);
    let late_throws = count_over(&mut late, 10);
    assert!(late_throws >= early_throws, "it did not get faster: {early_throws} -> {late_throws}");
    assert!(late_throws < early_throws * 4, "it became a wall: {early_throws} -> {late_throws}");
}

#[test]
fn restarting_clears_the_board_and_keeps_the_best() {
    let mut world = one_fruit();
    swing(&mut world, Vec2::new(500.0, 360.0), Vec2::new(800.0, 360.0));
    world.over = Some(Over::Missed);
    let best = world.score;

    world.restart();
    assert_eq!(world.score, 0);
    assert_eq!(world.lives, LIVES);
    assert!(world.over.is_none());
    assert!(world.targets.is_empty());
    assert_eq!(world.best, best, "the best score survived");
}

#[test]
fn a_stalled_frame_does_not_teleport_everything_past_the_blade() {
    // A long dt otherwise moves every target further than the blade is wide,
    // and the swing passes through nothing.
    let mut world = one_fruit();
    world.targets[0].velocity = Vec2::new(0.0, 600.0);
    world.update(10.0);
    assert!(
        world.targets[0].position.y < HEIGHT * 2.0,
        "a ten-second step threw it to {}",
        world.targets[0].position.y
    );
}

#[test]
fn a_broken_timestep_is_ignored() {
    let mut world = one_fruit();
    let before = world.targets[0].position;
    world.update(f32::NAN);
    world.update(-1.0);
    assert_eq!(world.targets[0].position, before);
}

#[test]
fn the_segment_test_is_the_game() {
    // Endpoints inside, the middle grazing, and a near miss.
    let centre = Vec2::new(100.0, 100.0);
    assert!(segment_hits_circle(centre, Vec2::new(500.0, 500.0), centre, 10.0), "starts inside");
    assert!(segment_hits_circle(Vec2::new(0.0, 100.0), Vec2::new(200.0, 100.0), centre, 10.0));
    assert!(
        segment_hits_circle(Vec2::new(0.0, 109.0), Vec2::new(200.0, 109.0), centre, 10.0),
        "grazing counts"
    );
    assert!(!segment_hits_circle(Vec2::new(0.0, 111.0), Vec2::new(200.0, 111.0), centre, 10.0));
    // A segment that stops short must not cut: the blade has a length, and
    // extending it to an infinite line cuts things behind the player.
    assert!(!segment_hits_circle(Vec2::new(0.0, 100.0), Vec2::new(50.0, 100.0), centre, 10.0));
    // A zero-length segment is a point, and the point test still holds.
    assert!(segment_hits_circle(centre, centre, centre, 10.0));
}

#[test]
fn the_window_maps_onto_the_play_area_without_stretching() {
    // A stretched mapping puts the pointer somewhere other than where it
    // looks, in one axis only, which is maddening and hard to see.
    let (scale, offset) = draw::fit(1920, 1080);
    assert!((scale - 1.5).abs() < 1.0e-5, "{scale}");
    assert!(offset.x.abs() < 1.0e-3 && offset.y.abs() < 1.0e-3, "16:9 needs no bars");

    // A square window letterboxes top and bottom, not left and right.
    let (_, offset) = draw::fit(1000, 1000);
    assert!(offset.x.abs() < 1.0e-3);
    assert!(offset.y > 0.0);
}

#[test]
fn the_centre_of_the_window_is_the_centre_of_the_play_area() {
    for (w, h) in [(1280, 720), (1920, 1080), (800, 800), (640, 480)] {
        let middle = draw::to_game(Vec2::new(w as f32 * 0.5, h as f32 * 0.5), w, h);
        assert!((middle.x - WIDTH * 0.5).abs() < 0.5, "{w}x{h}: {middle:?}");
        assert!((middle.y - HEIGHT * 0.5).abs() < 0.5, "{w}x{h}: {middle:?}");
    }
}

#[test]
fn the_top_of_the_window_is_the_top_of_the_play_area() {
    // Game space is y-up and the window is y-down. Getting this backwards
    // puts the blade where the player is not pointing.
    let top = draw::to_game(Vec2::new(640.0, 0.0), 1280, 720);
    assert!((top.y - HEIGHT).abs() < 0.5, "{top:?}");
    let bottom = draw::to_game(Vec2::new(640.0, 720.0), 1280, 720);
    assert!(bottom.y.abs() < 0.5, "{bottom:?}");
}

#[test]
fn a_frame_of_geometry_is_valid_and_reuses_its_buffers() {
    let mut world = World::new(5);
    for _ in 0..120 {
        world.update(STEP);
    }
    let mut frame = draw::Frame::new();
    frame.build(&world);
    assert!(!frame.indices.is_empty(), "twenty frames in, nothing was drawn");
    assert!(frame.indices.iter().all(|i| (*i as usize) < frame.vertices.len()));
    assert_eq!(frame.indices.len() % 3, 0);

    let pointer = frame.vertices.as_ptr();
    for _ in 0..200 {
        world.update(STEP);
        frame.build(&world);
    }
    assert_eq!(frame.vertices.as_ptr(), pointer, "the frame buffer reallocated");
}

#[test]
fn a_game_plays_itself_for_a_minute_without_breaking() {
    // A soak: nothing here asserts a score, only that a minute of play leaves
    // every invariant standing.
    let mut world = World::new(99);
    let mut frame = draw::Frame::new();
    for i in 0..(60 * 60) {
        // A blade sweeping back and forth, which cuts some things and misses
        // others.
        let t = i as f32 * STEP;
        let x = WIDTH * 0.5 + (t * 3.0).sin() * WIDTH * 0.45;
        let y = HEIGHT * 0.5 + (t * 2.0).cos() * HEIGHT * 0.3;
        world.blade.push(Vec2::new(x, y), true);
        world.update(STEP);
        frame.build(&world);

        assert!(world.lives <= LIVES);
        assert!(frame.indices.iter().all(|i| (*i as usize) < frame.vertices.len()));
        for target in &world.targets {
            assert!(target.position.length().is_finite());
            assert!(target.radius > 0.0);
        }
        if world.over.is_some() {
            world.restart();
        }
    }
}

#[test]
fn the_autopilot_scores() {
    // Also the game's own self-check: if a minute of competent play scores
    // nothing, something is broken that the unit tests did not catch.
    use crate::autopilot::Autopilot;

    let mut world = World::new(2);
    let mut hand = Autopilot::new();
    for _ in 0..(60 * 60) {
        let at = hand.step(&world, STEP);
        world.blade.push(at, true);
        world.update(STEP);
        if world.over.is_some() {
            world.restart();
        }
    }
    assert!(world.best > 100, "a minute of autopilot scored {}", world.best);
}

#[test]
fn the_autopilot_will_not_swing_through_a_bomb() {
    // The one thing it must get right. A hand that cuts bombs is a demo that
    // is always on the game-over screen.
    use crate::autopilot::Autopilot;
    use crate::game::Target;

    let mut world = World::new(4);
    world.targets.clear();
    // A fruit straight ahead with a bomb directly between.
    world.targets.push(Target {
        position: Vec2::new(WIDTH * 0.5, 600.0),
        velocity: Vec2::ZERO,
        radius: 40.0,
        angle: 0.0,
        spin: 0.0,
        kind: Kind::Fruit,
        colour: 0,
        sliced: None,
    });
    world.targets.push(Target {
        position: Vec2::new(WIDTH * 0.5, 450.0),
        velocity: Vec2::ZERO,
        radius: 40.0,
        angle: 0.0,
        spin: 0.0,
        kind: Kind::Bomb,
        colour: 0,
        sliced: None,
    });

    let mut hand = Autopilot::new();
    for _ in 0..120 {
        let at = hand.step(&world, STEP);
        world.blade.push(at, true);
        world.update(STEP);
        // Looked up by kind, not by index: the world throws fresh targets
        // while this runs, so index 1 stops being the bomb almost at once.
        assert!(
            world.targets.iter().filter(|t| t.kind == Kind::Bomb).all(|t| !t.is_sliced()),
            "it cut a bomb"
        );
    }
    assert_eq!(world.over, None, "the game ended, so something was cut that should not be");
}

#[test]
fn one_blade_point_per_update_still_cuts() {
    // The real loop pushes ONE point per update; every other test here pushes
    // two before updating, which is not what the game does.
    let mut world = one_fruit();
    let mut x = 400.0_f32;
    let mut cut = false;
    for _ in 0..40 {
        world.blade.push(Vec2::new(x, 360.0), true);
        world.update(STEP);
        x += 20.0;
        if world.targets.iter().any(crate::game::Target::is_sliced) {
            cut = true;
            break;
        }
    }
    assert!(cut, "a mouse moving 20 units a frame across the fruit never cut it");
}
