// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! Sounds, synthesized rather than loaded.
//!
//! The engine reads WAV now, but this game ships no files: a slice is a short
//! filtered noise burst and a bomb is a decaying thump, both cheaper to write
//! than to record. It also keeps the repository to source, which is the point
//! of a programming-first engine.

use mua_audio::Sound;
use mua_audio_out::AudioPlayer;
use mua_procgen::Rng;

use crate::game::Event;

/// Every sound the game makes.
pub struct Bank {
    slice: Sound,
    boom: Sound,
    missed: Sound,
    combo: Sound,
}

impl Bank {
    /// Builds the bank at a sample rate.
    pub fn new(rate: u32) -> Self {
        Self {
            slice: swish(rate),
            boom: thump(rate),
            missed: blip(rate, 220.0, 0.18),
            combo: blip(rate, 880.0, 0.12),
        }
    }

    /// Plays whatever happened this frame.
    pub fn play(&self, audio: &AudioPlayer, events: &[Event]) {
        if events.is_empty() {
            return;
        }
        audio.with_mixer(|mixer| {
            for event in events {
                let sound = match event {
                    Event::Slice(..) => &self.slice,
                    Event::Boom(_) => &self.boom,
                    Event::Missed => &self.missed,
                    Event::Combo(_) => &self.combo,
                };
                mixer.play(sound);
            }
        });
    }
}

/// A short noise burst that falls in pitch — a blade through air.
fn swish(rate: u32) -> Sound {
    let mut rng = Rng::new(0x5_11CE);
    let length = (rate as f32 * 0.14) as usize;
    let mut samples = Vec::with_capacity(length);
    // A one-pole low-pass whose cutoff drops over the burst. White noise on
    // its own is a hiss; the sweep is what makes it a movement.
    let mut last = 0.0_f32;
    for i in 0..length {
        let t = i as f32 / length as f32;
        let noise = rng.range_f32(-1.0, 1.0);
        let cutoff = 0.55 * (1.0 - t) + 0.05;
        last += (noise - last) * cutoff;
        let envelope = (1.0 - t).powf(2.2);
        samples.push(last * envelope * 0.5);
    }
    Sound::from_samples(rate, samples)
}

/// A low thump with a fast attack — a bomb.
fn thump(rate: u32) -> Sound {
    let length = (rate as f32 * 0.45) as usize;
    let mut rng = Rng::new(0xB0_0B);
    let mut samples = Vec::with_capacity(length);
    for i in 0..length {
        let t = i as f32 / length as f32;
        // The pitch falls away, which is what a body of air does when it is
        // suddenly displaced.
        let frequency = 120.0 * (1.0 - t * 0.7);
        let phase = std::f32::consts::TAU * frequency * (i as f32 / rate as f32);
        let body = phase.sin();
        let grit = rng.range_f32(-1.0, 1.0) * (1.0 - t).powi(6) * 0.4;
        samples.push((body + grit) * (1.0 - t).powf(1.6) * 0.7);
    }
    Sound::from_samples(rate, samples)
}

/// A plain tone, for the notices that are not slices.
fn blip(rate: u32, frequency: f32, seconds: f32) -> Sound {
    let length = (rate as f32 * seconds) as usize;
    let mut samples = Vec::with_capacity(length);
    for i in 0..length {
        let t = i as f32 / length as f32;
        let phase = std::f32::consts::TAU * frequency * (i as f32 / rate as f32);
        // A soft attack and release: a square-edged envelope clicks, and the
        // click is louder than the tone.
        let envelope = (t * 24.0).min(1.0).min((1.0 - t) * 6.0).max(0.0);
        samples.push(phase.sin() * envelope * 0.25);
    }
    Sound::from_samples(rate, samples)
}
