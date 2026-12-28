// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! The rules, with no window and no renderer in sight.
//!
//! Everything here is a function of state and time, so the whole game is
//! testable without opening anything. That is not purity for its own sake: a
//! slicing game is a geometry problem, and geometry problems are exactly the
//! kind you want to debug in a test rather than by swinging a mouse.

use mua_math::Vec2;
use mua_procgen::Rng;

/// Play area, in game units. The window scales to it, so the rules do not
/// change when the window does.
pub const WIDTH: f32 = 1280.0;
/// Play area height.
pub const HEIGHT: f32 = 720.0;

/// Downward acceleration, units per second squared.
const GRAVITY: f32 = 900.0;

/// Lives at the start.
pub const LIVES: u32 = 3;

/// Longest timestep the simulation will integrate at once.
///
/// A stalled frame otherwise teleports every target through the blade, which
/// reads as the blade missing.
const MAX_STEP: f32 = 0.05;

/// How long a blade point stays on the trail, in seconds.
const BLADE_MEMORY: f32 = 0.18;

/// What a target is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Slice it for points.
    Fruit,
    /// Slicing it costs a life. Let it fall.
    Bomb,
}

/// One thing in the air.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    /// Centre, in game units, y **up**.
    pub position: Vec2,
    /// Units per second.
    pub velocity: Vec2,
    /// Radius in units.
    pub radius: f32,
    /// Current spin, radians.
    pub angle: f32,
    /// Radians per second.
    pub spin: f32,
    /// Fruit or bomb.
    pub kind: Kind,
    /// Which of the palette's colours it wears.
    pub colour: usize,
    /// Set when sliced, so the halves can fly apart before it is removed.
    pub sliced: Option<Sliced>,
}

/// A target after it has been cut.
#[derive(Clone, Copy, Debug)]
pub struct Sliced {
    /// Seconds since the cut.
    pub age: f32,
    /// The direction the blade was travelling, which is how the halves part.
    pub along: Vec2,
}

impl Target {
    /// `true` once it has been cut.
    pub const fn is_sliced(&self) -> bool {
        self.sliced.is_some()
    }
}

/// Where the blade has been recently.
#[derive(Clone, Debug, Default)]
pub struct Blade {
    /// Most recent last. Each point carries its age.
    points: Vec<(Vec2, f32)>,
    /// Whether the player is currently swinging.
    down: bool,
}

impl Blade {
    /// An empty blade.
    pub const fn new() -> Self {
        Self { points: Vec::new(), down: false }
    }

    /// The trail, oldest first.
    pub fn points(&self) -> &[(Vec2, f32)] {
        &self.points
    }

    /// `true` while the button is held.
    pub const fn is_down(&self) -> bool {
        self.down
    }

    /// The segment cut this frame, if the blade moved far enough to cut.
    ///
    /// A stationary pointer is not a blade. Without this, resting the cursor
    /// where a target will arrive slices it, which is not playing.
    pub fn stroke(&self) -> Option<(Vec2, Vec2)> {
        if !self.down || self.points.len() < 2 {
            return None;
        }
        let last = self.points[self.points.len() - 1].0;
        let previous = self.points[self.points.len() - 2].0;
        if (last - previous).length() < 4.0 {
            return None;
        }
        Some((previous, last))
    }

    /// Records where the pointer is.
    pub fn push(&mut self, at: Vec2, down: bool) {
        if down && !self.down {
            // A new swing starts clean, or it would cut along the line from
            // wherever the pointer was lifted.
            self.points.clear();
        }
        self.down = down;
        if down {
            self.points.push((at, 0.0));
        }
    }

    /// Ages the trail and drops what has faded.
    pub fn update(&mut self, dt: f32) {
        for (_, age) in &mut self.points {
            *age += dt;
        }
        self.points.retain(|(_, age)| *age < BLADE_MEMORY);
    }
}

/// Why the game ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    /// Three fruit went past.
    Missed,
    /// A bomb was cut.
    Bomb,
}

/// The whole game.
pub struct World {
    /// Everything in the air.
    pub targets: Vec<Target>,
    /// The blade.
    pub blade: Blade,
    /// Points.
    pub score: u32,
    /// Best this session.
    pub best: u32,
    /// Lives left.
    pub lives: u32,
    /// Set when the game is over.
    pub over: Option<Over>,
    /// How many were cut in the current swing, for the combo bonus.
    pub combo: u32,
    /// Seconds until the next throw.
    next_throw: f32,
    /// Seconds played, which is what difficulty follows.
    elapsed: f32,
    rng: Rng,
    /// What happened this frame, for the sound and the effects.
    pub events: Vec<Event>,
}

/// Something worth a sound or a puff of particles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A fruit was cut, at this point, in this colour.
    Slice(Vec2, usize),
    /// A bomb was cut.
    Boom(Vec2),
    /// A fruit fell past.
    Missed,
    /// A combo of this many landed.
    Combo(u32),
}

impl World {
    /// A new game.
    pub fn new(seed: u64) -> Self {
        Self {
            targets: Vec::new(),
            blade: Blade::new(),
            score: 0,
            best: 0,
            lives: LIVES,
            over: None,
            combo: 0,
            next_throw: 0.6,
            elapsed: 0.0,
            rng: Rng::new(seed),
            events: Vec::new(),
        }
    }

    /// Starts again, keeping the best score.
    pub fn restart(&mut self) {
        let best = self.best.max(self.score);
        let seed = self.rng.next_u64();
        *self = Self::new(seed);
        self.best = best;
    }

    /// How often a throw happens now, in seconds.
    ///
    /// Gets faster with time and stops getting faster, so the game has a
    /// shape rather than becoming a wall.
    fn throw_interval(&self) -> f32 {
        (1.1 - self.elapsed * 0.012).max(0.35)
    }

    /// Advances everything by `dt` seconds.
    pub fn update(&mut self, dt: f32) {
        self.events.clear();
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(MAX_STEP);
        self.blade.update(dt);

        if self.over.is_some() {
            // The last throws still fall, so the screen settles rather than
            // freezing mid-air.
            self.integrate(dt);
            self.targets.retain(|t| t.position.y > -200.0);
            return;
        }

        self.elapsed += dt;
        self.next_throw -= dt;
        if self.next_throw <= 0.0 {
            self.next_throw = self.throw_interval();
            self.throw();
        }

        self.cut();
        self.integrate(dt);
        self.retire();
    }

    /// Launches one target from below the bottom edge.
    fn throw(&mut self) {
        // A bomb every so often, never in the first few seconds — being killed
        // before you have understood the game is not difficulty.
        let bomb = self.elapsed > 6.0 && self.rng.chance(0.14);
        let x = self.rng.range_f32(WIDTH * 0.15, WIDTH * 0.85);

        // Aimed to peak inside the screen rather than above it: a target that
        // leaves the top is a target nobody could have cut.
        let peak = self.rng.range_f32(HEIGHT * 0.55, HEIGHT * 0.85);
        let speed = (2.0 * GRAVITY * peak).sqrt();
        // Leaning toward the middle, so throws from the edges come back
        // across the play area instead of straight up the side.
        let drift = (WIDTH * 0.5 - x) * self.rng.range_f32(0.25, 0.75);

        self.targets.push(Target {
            position: Vec2::new(x, -60.0),
            velocity: Vec2::new(drift * 0.6, speed),
            radius: self.rng.range_f32(36.0, 54.0),
            angle: self.rng.range_f32(0.0, std::f32::consts::TAU),
            spin: self.rng.range_f32(-3.0, 3.0),
            kind: if bomb { Kind::Bomb } else { Kind::Fruit },
            colour: self.rng.range_u32(0, 5) as usize,
            sliced: None,
        });
    }

    /// Moves everything.
    fn integrate(&mut self, dt: f32) {
        for target in &mut self.targets {
            target.velocity.y -= GRAVITY * dt;
            target.position += target.velocity * dt;
            target.angle += target.spin * dt;
            if let Some(sliced) = &mut target.sliced {
                sliced.age += dt;
            }
        }
    }

    /// Tests the blade against everything and resolves what it hits.
    fn cut(&mut self) {
        let Some((from, to)) = self.blade.stroke() else {
            // The swing is over: whatever the combo was, it is spent.
            if !self.blade.is_down() {
                self.combo = 0;
            }
            return;
        };
        let direction = {
            let d = to - from;
            if d.length_squared() > 1.0e-6 {
                d / d.length()
            } else {
                Vec2::new(1.0, 0.0)
            }
        };

        let mut cut_this_frame = 0;
        let mut bomb_at = None;
        for target in &mut self.targets {
            if target.is_sliced() {
                continue;
            }
            if !segment_hits_circle(from, to, target.position, target.radius) {
                continue;
            }
            target.sliced = Some(Sliced { age: 0.0, along: direction });
            match target.kind {
                Kind::Fruit => {
                    cut_this_frame += 1;
                    self.events.push(Event::Slice(target.position, target.colour));
                }
                Kind::Bomb => bomb_at = Some(target.position),
            }
        }

        if let Some(at) = bomb_at {
            self.events.push(Event::Boom(at));
            self.over = Some(Over::Bomb);
            self.best = self.best.max(self.score);
            return;
        }

        if cut_this_frame > 0 {
            self.score += cut_this_frame * 10;
            self.combo += cut_this_frame;
            // The bonus is for the *swing*, not the frame, so a long sweep
            // through five fruit pays even though it crosses them over
            // several frames.
            if self.combo > 1 {
                self.score += (self.combo - 1) * 5;
                self.events.push(Event::Combo(self.combo));
            }
            self.best = self.best.max(self.score);
        }
    }

    /// Removes what has left the screen, and charges for the fruit that did.
    fn retire(&mut self) {
        let mut missed = 0;
        self.targets.retain(|target| {
            // Below the bottom and heading down. A target still rising from
            // its launch point is not gone.
            let gone = target.position.y < -target.radius - 40.0 && target.velocity.y < 0.0;
            if gone && !target.is_sliced() && target.kind == Kind::Fruit {
                missed += 1;
            }
            // A sliced target's halves are kept briefly so they can fly apart.
            let faded = target.sliced.is_some_and(|s| s.age > 1.2);
            !gone && !faded
        });

        for _ in 0..missed {
            self.events.push(Event::Missed);
            self.lives = self.lives.saturating_sub(1);
        }
        if self.lives == 0 && self.over.is_none() {
            self.over = Some(Over::Missed);
            self.best = self.best.max(self.score);
        }
    }
}

/// Does the segment `a`–`b` come within `radius` of `centre`?
///
/// The whole game is this function. A point-in-circle test on the pointer
/// misses every fast swing — the pointer jumps tens of pixels between frames
/// and simply steps over the fruit — which feels like the game ignoring you.
pub fn segment_hits_circle(a: Vec2, b: Vec2, centre: Vec2, radius: f32) -> bool {
    let along = b - a;
    let length_squared = along.length_squared();
    let to_centre = centre - a;

    // A degenerate segment is a point, and the point test is still right.
    let t = if length_squared <= 1.0e-6 {
        0.0
    } else {
        (to_centre.dot(along) / length_squared).clamp(0.0, 1.0)
    };
    let closest = a + along * t;
    (centre - closest).length_squared() <= radius * radius
}
