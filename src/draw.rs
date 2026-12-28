// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! Turning the world into triangles.
//!
//! Everything is generated: a circle is a fan, a blade is a strip of quads,
//! and there is not an image file in the repository. That is the engine's own
//! position — code is the authoritative description of a scene — and it means
//! this game clones and runs with nothing to download.

use mua_math::{Vec2, Vec3};
use mua_rhi::Vertex;

use crate::game::{Kind, Target, World, HEIGHT, WIDTH};

/// Fruit colours, bright enough to read against the background at a glance.
pub const PALETTE: [[u8; 4]; 5] = [
    [235, 70, 90, 255],   // strawberry
    [250, 170, 50, 255],  // orange
    [245, 225, 80, 255],  // lemon
    [120, 210, 90, 255],  // lime
    [160, 110, 230, 255], // plum
];

/// How many segments a circle is drawn with.
///
/// Sixteen is round enough at this size and cheap enough that nothing
/// notices. A circle drawn with eight looks deliberate, which is worse.
const SEGMENTS: usize = 16;

/// Geometry for one frame, reused.
#[derive(Default)]
pub struct Frame {
    /// Vertices in game units, y **up**.
    pub vertices: Vec<Vertex>,
    /// Triangle indices.
    pub indices: Vec<u32>,
}

impl Frame {
    /// An empty frame.
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears it, keeping the allocation. It is rebuilt every frame.
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
    }

    /// Adds a convex fan around `centre`.
    fn fan(&mut self, centre: Vec2, points: impl Iterator<Item = Vec2>, colour: [u8; 4]) {
        let base = self.vertices.len() as u32;
        self.push(centre, colour);
        let mut count = 0_u32;
        for point in points {
            self.push(point, colour);
            count += 1;
        }
        for i in 1..count {
            self.indices.extend_from_slice(&[base, base + i, base + i + 1]);
        }
    }

    /// Adds one vertex.
    fn push(&mut self, at: Vec2, colour: [u8; 4]) {
        self.vertices.push(Vertex {
            position: Vec3::new(at.x, at.y, 0.0),
            // Facing the viewer, so the lit shader shades it fully rather than
            // leaving the whole game in shadow.
            normal: Vec3::Z,
            uv: mua_math::Vec2::new(0.0, 0.0),
            color: colour,
        });
    }

    /// Adds a circle, or an arc of one.
    fn disc(&mut self, centre: Vec2, radius: f32, from: f32, sweep: f32, colour: [u8; 4]) {
        let points = (0..=SEGMENTS).map(|i| {
            let angle = from + sweep * (i as f32 / SEGMENTS as f32);
            centre + Vec2::new(angle.cos(), angle.sin()) * radius
        });
        self.fan(centre, points, colour);
    }

    /// Adds a quad from four corners, wound counter-clockwise.
    fn quad(&mut self, a: Vec2, b: Vec2, c: Vec2, d: Vec2, colour: [u8; 4]) {
        let base = self.vertices.len() as u32;
        for point in [a, b, c, d] {
            self.push(point, colour);
        }
        self.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Builds the whole world.
    pub fn build(&mut self, world: &World) {
        self.clear();
        self.backdrop();
        for target in &world.targets {
            self.target(target);
        }
        self.blade(world);
    }

    /// A band at the bottom, so the play area has a floor to read against.
    fn backdrop(&mut self) {
        self.quad(
            Vec2::new(0.0, 0.0),
            Vec2::new(WIDTH, 0.0),
            Vec2::new(WIDTH, 70.0),
            Vec2::new(0.0, 70.0),
            [26, 28, 40, 255],
        );
    }

    /// One target, whole or in halves.
    fn target(&mut self, target: &Target) {
        let colour = match target.kind {
            Kind::Fruit => PALETTE[target.colour % PALETTE.len()],
            Kind::Bomb => [40, 40, 46, 255],
        };

        match target.sliced {
            None => {
                self.disc(target.position, target.radius, 0.0, std::f32::consts::TAU, colour);
                self.decoration(target, colour);
            }
            Some(sliced) => {
                // The two halves slide apart along the cut's normal, which is
                // what makes the slice read as a slice rather than a vanish.
                let normal = Vec2::new(-sliced.along.y, sliced.along.x);
                let gap = normal * (sliced.age * 150.0);
                let drop = Vec2::new(0.0, -sliced.age * sliced.age * 260.0);
                let cut = sliced.along.y.atan2(sliced.along.x);

                for side in [1.0_f32, -1.0] {
                    let centre = target.position + gap * side + drop;
                    self.disc(
                        centre,
                        target.radius,
                        cut + if side > 0.0 { 0.0 } else { std::f32::consts::PI },
                        std::f32::consts::PI,
                        colour,
                    );
                }
            }
        }
    }

    /// The marking that says which way a target is spinning.
    ///
    /// Without it a circle is a circle however fast it turns, and the spin —
    /// which the physics does compute — is invisible.
    fn decoration(&mut self, target: &Target, colour: [u8; 4]) {
        let inner = match target.kind {
            Kind::Fruit => [
                colour[0].saturating_sub(60),
                colour[1].saturating_sub(60),
                colour[2].saturating_sub(60),
                255,
            ],
            // A fuse, so a bomb is unmistakable before it is too late.
            Kind::Bomb => [230, 90, 40, 255],
        };
        let offset = Vec2::new(target.angle.cos(), target.angle.sin()) * (target.radius * 0.45);
        self.disc(target.position + offset, target.radius * 0.3, 0.0, std::f32::consts::TAU, inner);
    }

    /// The blade trail: a strip that narrows and fades toward the tail.
    fn blade(&mut self, world: &World) {
        let points = world.blade.points();
        if points.len() < 2 {
            return;
        }
        for window in points.windows(2) {
            let (from, age) = window[0];
            let (to, _) = window[1];
            let direction = to - from;
            if direction.length_squared() < 1.0e-6 {
                continue;
            }
            let normal = Vec2::new(-direction.y, direction.x) / direction.length();
            // Newer points are fatter, so the blade has a tip and a tail.
            let fade = (1.0 - age / 0.18).clamp(0.0, 1.0);
            let half = 1.0 + 7.0 * fade;
            let alpha = (220.0 * fade) as u8;

            self.quad(
                from + normal * half,
                from - normal * half,
                to - normal * half,
                to + normal * half,
                [255, 255, 255, alpha],
            );
        }
    }
}

/// Maps a window pixel to game units, y **up**.
///
/// The play area is a fixed size and the window is not. Letterboxing rather
/// than stretching, so a target is round in a wide window too — and so the
/// pointer lands where it looks like it lands, which a stretched mapping gets
/// subtly wrong in one axis.
pub fn to_game(pixel: Vec2, width: u32, height: u32) -> Vec2 {
    let (scale, offset) = fit(width, height);
    Vec2::new((pixel.x - offset.x) / scale, HEIGHT - (pixel.y - offset.y) / scale)
}

/// The scale and letterbox offset for a window of this size.
pub fn fit(width: u32, height: u32) -> (f32, Vec2) {
    let w = width.max(1) as f32;
    let h = height.max(1) as f32;
    let scale = (w / WIDTH).min(h / HEIGHT);
    (scale, Vec2::new((w - WIDTH * scale) * 0.5, (h - HEIGHT * scale) * 0.5))
}
