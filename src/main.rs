// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! Slicer 2D — swing through the fruit, leave the bombs alone.
//!
//! An example game, and a load-bearing one: it is the first thing built *on*
//! MUA Engine rather than inside it, which is the only way to find out what
//! the engine is actually like to use.
//!
//! ```text
//! make run          play it
//! make demo         six hundred frames and exit, for a screenshot
//! make test         the rules, without a window
//! ```

mod audio;
mod autopilot;
mod draw;
mod game;

use std::process::ExitCode;

use autopilot::Autopilot;
use draw::Frame;
use game::{Over, World, HEIGHT, WIDTH};
use mua_app::{App, AppConfig, AppError, Context, Game, RenderContext};
use mua_math::{Mat4, Vec2};
use mua_platform::{Button, Key};
use mua_rhi::{CullMode, DrawCall, Viewport};
use mua_sprite::{Font, SpriteBatch};

/// Pixels per game unit at the reference size, for the HUD's text.
const TEXT_SCALE: f32 = 2.0;

/// The game, plus everything it needs to show itself.
struct Slicer {
    world: World,
    frame: Frame,
    sounds: audio::Bank,
    batch: SpriteBatch,
    font: Font,
    /// Where the pointer was last frame, in game units.
    pointer: Vec2,
    /// A hand that plays by itself, for `make demo` and for the self-check.
    autopilot: Option<Autopilot>,
}

impl Slicer {
    fn new() -> Self {
        Self {
            world: World::new(0x0511_CE2D),
            frame: Frame::new(),
            sounds: audio::Bank::new(48_000),
            batch: SpriteBatch::with_capacity(256),
            font: Font::built_in(),
            pointer: Vec2::new(WIDTH * 0.5, HEIGHT * 0.5),
            autopilot: None,
        }
    }

    /// Lets the game play itself.
    fn with_autopilot(mut self) -> Self {
        self.autopilot = Some(Autopilot::new());
        self
    }

    /// Draws the score, the lives and whatever the game wants to say.
    fn hud(&mut self, width: u32, height: u32) {
        self.batch.clear();
        let (scale, offset) = draw::fit(width, height);
        // The HUD is laid out in game units and scaled with the play area, so
        // it sits in the same place at every window size.
        let at = |x: f32, y: f32| Vec2::new(offset.x + x * scale, offset.y + y * scale);
        let size = TEXT_SCALE * scale;

        let score = format!("SCORE {}", self.world.score);
        let top = at(24.0, 20.0);
        self.batch.text(&self.font, &score, top.x, top.y, size, [255, 255, 255, 255]);

        let best = format!("BEST {}", self.world.best.max(self.world.score));
        let (best_width, _) = self.font.measure(&best, size);
        let right = at(WIDTH - 24.0, 20.0);
        self.batch.text(
            &self.font,
            &best,
            right.x - best_width,
            right.y,
            size,
            [170, 180, 200, 255],
        );

        // Lives as pips rather than a number: it is read at a glance, and at a
        // glance is all the attention a player has spare.
        for i in 0..game::LIVES {
            let filled = i < self.world.lives;
            let centre = at(28.0 + i as f32 * 26.0, 58.0);
            self.batch.rect(
                centre.x,
                centre.y,
                16.0 * scale,
                16.0 * scale,
                if filled { [235, 70, 90, 255] } else { [70, 72, 86, 255] },
            );
        }

        if self.world.combo > 1 {
            let combo = format!("{} COMBO", self.world.combo);
            let (w, _) = self.font.measure(&combo, size);
            let centre = at(WIDTH * 0.5, 100.0);
            self.batch.text(
                &self.font,
                &combo,
                centre.x - w * 0.5,
                centre.y,
                size,
                [250, 225, 90, 255],
            );
        }

        if let Some(over) = self.world.over {
            let message = match over {
                Over::Bomb => "YOU CUT A BOMB",
                Over::Missed => "GAME OVER",
            };
            let (w, _) = self.font.measure(message, size * 2.0);
            let centre = at(WIDTH * 0.5, HEIGHT * 0.45);
            self.batch.text(
                &self.font,
                message,
                centre.x - w * 0.5,
                centre.y,
                size * 2.0,
                [255, 255, 255, 255],
            );

            let again = "SPACE TO PLAY AGAIN";
            let (w, _) = self.font.measure(again, size);
            let below = at(WIDTH * 0.5, HEIGHT * 0.45 + 60.0);
            self.batch.text(
                &self.font,
                again,
                below.x - w * 0.5,
                below.y,
                size,
                [170, 180, 200, 255],
            );
        }
    }

    /// The matrix that maps game units onto the window.
    ///
    /// Game space has y **up** and the window has y down, which is the flip
    /// in here — once, rather than at every call site.
    ///
    /// Built directly rather than with `Camera2d`, which is a screen-space
    /// camera and clamps its height positive: the flip cannot be expressed as
    /// a negative height there, and trying produces a view one pixel tall.
    ///
    /// The bounds cover the whole window, not just the play area, so the
    /// letterbox bars stay the clear colour instead of stretching the game
    /// into them.
    fn camera(width: u32, height: u32) -> Mat4 {
        let (scale, offset) = draw::fit(width, height);
        let w = width.max(1) as f32;
        let h = height.max(1) as f32;

        let left = -offset.x / scale;
        let right = (w - offset.x) / scale;
        // Window y grows downward, game y grows upward: the top edge of the
        // window is the *larger* game coordinate.
        let top = HEIGHT + offset.y / scale;
        let bottom = HEIGHT - (h - offset.y) / scale;

        Mat4::orthographic_rh(left, right, bottom, top, -1.0, 1.0)
    }
}

impl Game for Slicer {
    fn update(&mut self, ctx: &mut Context<'_>) {
        if ctx.input.pressed(Key::Escape) {
            ctx.quit();
        }
        if self.world.over.is_some() && ctx.input.pressed(Key::Space) {
            self.world.restart();
        }

        let held = if let Some(hand) = &mut self.autopilot {
            self.pointer = hand.step(&self.world, ctx.dt);
            // Always swinging: the hand has no reason to lift, and a blade
            // that is down is a blade that cuts.
            true
        } else {
            self.pointer = draw::to_game(ctx.input.mouse(), ctx.size.0, ctx.size.1);
            ctx.input.button_held(Button::Left)
        };
        self.world.blade.push(self.pointer, held);

        // Playing itself, it should also keep playing: a demo that stops at
        // the first bomb shows five seconds of game.
        if self.autopilot.is_some() && self.world.over.is_some() {
            self.world.restart();
        }

        self.world.update(ctx.dt);

        if let Some(audio) = ctx.audio {
            self.sounds.play(audio, &self.world.events);
        }
    }

    fn render(&mut self, ctx: &mut RenderContext<'_>) {
        let (width, height) = ctx.size;
        self.frame.build(&self.world);

        if !self.frame.indices.is_empty() {
            let camera = Self::camera(width, height);
            // The untextured overlay: no depth, drawn in the order it is
            // built, which is what 2D wants. Painter's order is the whole
            // depth model here.
            let _ = ctx.device.draw_overlay(
                width,
                height,
                &DrawCall {
                    vertices: &self.frame.vertices,
                    indices: &self.frame.indices,
                    viewport: Viewport::full(width, height),
                    // No culling: a fan's winding depends on which way the
                    // blade swung, and half of them would vanish.
                    cull: CullMode::None,
                },
                &camera,
            );
        }

        self.hud(width, height);
        ctx.batch.append(&self.batch);
    }
}

fn main() -> ExitCode {
    let frames: Option<u64> = std::env::var("MUA_SLICER_FRAMES").ok().and_then(|v| v.parse().ok());
    // A frames-limited run has nobody holding the mouse, so it would be a
    // recording of GAME OVER. Autopilot unless someone says otherwise.
    let demo = std::env::var("MUA_SLICER_DEMO").map_or(frames.is_some(), |v| v != "0");

    let app = match App::new(AppConfig {
        title: "Slicer 2D — MUA Engine",
        width: 1280,
        height: 720,
        max_frames: frames,
        clear: [0.05, 0.06, 0.10, 1.0],
        ..AppConfig::default()
    }) {
        Ok(app) => app,
        Err(AppError::NoDisplay) => {
            eprintln!("Slicer 2D needs a display. Run `make test` for the rules instead.");
            return ExitCode::FAILURE;
        }
        Err(e) => {
            eprintln!("could not start: {e}");
            return ExitCode::FAILURE;
        }
    };

    println!("Slicer 2D");
    if demo {
        println!("  autopilot: the game plays itself");
    } else {
        println!("  drag to slice. bombs are not fruit.");
    }

    let game = if demo { Slicer::new().with_autopilot() } else { Slicer::new() };
    match app.run(game) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("\n{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
