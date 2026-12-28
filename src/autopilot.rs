// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! A hand that plays the game, for a demo and for a check.
//!
//! Two jobs. It makes `make demo` show the game *working* rather than a
//! screenshot of GAME OVER taken while nobody was holding the mouse. And it
//! lets the game verify itself the way every sample in this engine does: run
//! it, play it, and fail the build if it scored nothing.
//!
//! It is not an opponent and not clever. It goes for the nearest fruit and
//! refuses to swing through a bomb, which is the whole of the strategy.

use mua_math::Vec2;

use crate::game::{segment_hits_circle, Kind, World, HEIGHT, WIDTH};

/// How fast the hand moves, in units per second.
const SPEED: f32 = 2_600.0;

/// How far from a bomb a swing must stay.
///
/// The bomb's own radius plus the fruit's, near enough: a path that merely
/// grazes a bomb still ends the game.
const BOMB_CLEARANCE: f32 = 70.0;

/// The hand.
pub struct Autopilot {
    /// Where it currently is, in game units.
    pub at: Vec2,
}

impl Default for Autopilot {
    fn default() -> Self {
        Self::new()
    }
}

impl Autopilot {
    /// A hand resting in the middle.
    pub fn new() -> Self {
        Self { at: Vec2::new(WIDTH * 0.5, HEIGHT * 0.35) }
    }

    /// Moves toward something worth cutting and returns where it now is.
    pub fn step(&mut self, world: &World, dt: f32) -> Vec2 {
        let goal = self.choose(world).unwrap_or(Vec2::new(WIDTH * 0.5, HEIGHT * 0.3));
        let toward = goal - self.at;
        let distance = toward.length();
        let step = SPEED * dt;

        self.at = if distance <= step || distance < 1.0e-3 {
            goal
        } else {
            self.at + toward / distance * step
        };
        self.at
    }

    /// The best fruit to go for, if any is safe to reach.
    fn choose(&self, world: &World) -> Option<Vec2> {
        let bombs: Vec<&crate::game::Target> =
            world.targets.iter().filter(|t| t.kind == Kind::Bomb && !t.is_sliced()).collect();

        let mut best: Option<(f32, Vec2)> = None;
        for target in &world.targets {
            if target.kind != Kind::Fruit || target.is_sliced() {
                continue;
            }
            // Below the floor band it is already lost, and chasing it only
            // drags the hand down away from everything else.
            if target.position.y < 90.0 || target.position.y > HEIGHT {
                continue;
            }
            // The same segment test the blade uses, asked in the other
            // direction: would getting there cut something that must not be
            // cut?
            let through_a_bomb = bombs.iter().any(|bomb| {
                segment_hits_circle(
                    self.at,
                    target.position,
                    bomb.position,
                    bomb.radius + BOMB_CLEARANCE,
                )
            });
            if through_a_bomb {
                continue;
            }

            let distance = (target.position - self.at).length();
            if best.is_none_or(|(nearest, _)| distance < nearest) {
                best = Some((distance, target.position));
            }
        }
        best.map(|(_, at)| at)
    }
}
