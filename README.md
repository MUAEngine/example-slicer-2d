<!--
  SPDX-License-Identifier: MIT
  Copyright (c) 2026 Maifee Ul Asad
-->

# Slicer 2D

> Author: **Maifee Ul Asad** · License: **MIT**

A slicing arcade game, built **on** MUA Engine rather than inside it.

```bash
make run     # play it
make demo    # it plays itself, for a screenshot
make test    # the rules, without a window
make ci      # the gate
```

Drag to slice the fruit. Leave the bombs alone. Three misses and it is over.

---

## About the gameplay

The original *Slicer 2D* screenshots were not to hand when this was written, so
this is the **classic reading** of the name: fruit arcs up from below, a swing
of the pointer cuts what it crosses, bombs end the run. If the original played
differently, the rules live in one file — [`src/game.rs`](src/game.rs) — with no
rendering in it, so changing them is changing that file and nothing else.

## Why the logic has no renderer in it

A slicing game is a geometry problem, and geometry problems are the kind you
want to debug in a test rather than by swinging a mouse at them. `game.rs` is a
function of state and time; 28 tests drive it with no window open.

The one that matters most:

```rust
pub fn segment_hits_circle(a: Vec2, b: Vec2, centre: Vec2, radius: f32) -> bool
```

A point-in-circle test on the pointer misses every fast swing — the pointer
jumps tens of units between frames and steps straight over the fruit — and it
feels like the game ignoring you. The blade is a **segment**, so it cuts what it
passed through, not what it happened to land on.

## Nothing is loaded from disk

Every shape is generated: a fruit is a fan, a blade is a strip of quads, the
halves are two arcs sliding apart. Every sound is synthesized: a slice is a
noise burst through a falling low-pass, a bomb is a pitch-dropping thump. The
repository is source and nothing else, which is the engine's own position —
code is the authoritative description.

## It plays itself

`make demo` runs the autopilot: it goes for the nearest fruit and refuses to
swing through a bomb, using the same `segment_hits_circle` the blade uses, asked
in the other direction. That is also the self-check — a minute of competent play
that scores nothing means something broke that the unit tests did not catch.

## What this is for

It is the first thing built on the engine from outside, which is the only way to
find out what the engine is actually like to use. Two things it found already:

- `Camera2d` clamps its height positive, so a y-up game cannot express its flip
  as a negative height. The game builds its ortho matrix directly and says why.
- Pinning engine crates by `rev` while they reference each other by `branch`
  gives Cargo **two copies** of `mua_math`, and the same type from two copies is
  two types. See below.

## Pinning

The engine is not stable and does not claim to be. `Cargo.toml` tracks `main`,
and **`Cargo.lock` is committed** — it records an exact commit hash for every
engine crate, so a clone builds what this built. An upgrade is `cargo update`
and a commit that shows the hashes moving.

Pinning by `rev` in `Cargo.toml` is the obvious thing and it does not work here:
the engine crates depend on each other by branch, Cargo sees two sources for one
crate, and the build fails with *"multiple different versions of crate
`mua_math`"*. When the engine's own repositories pin each other by hash, this
can too.

## Related

- [app](https://github.com/MUAEngine/app) — the loop this plugs into
- [render](https://github.com/MUAEngine/render) — sprites, the RHI, particles
- [docs](https://github.com/MUAEngine/docs) — why any of it is shaped this way
