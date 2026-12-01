//! Headless game core for Snakewave.
//!
//! This crate is deliberately boring: **no ggez, no filesystem, no clock**.
//! `tick(dt_ms)` is pure logic — the caller (the ggez shell) drives it with
//! per-frame wall-clock deltas and renders from the public struct.
//!
//! Rules:
//! - 20x20 grid, top-left origin
//! - 3-segment spawn, head at (10,10), moving right
//! - 180° turns rejected; same-direction turns are a no-op
//! - wall/self collision → status `Over` (never panics)
//! - eating food → snake grows by 1, score += 10, speed ramps down
//!   (150 ms → 75 ms floor, −4 ms per eat)
//! - food is always on a free cell; on a full board it falls back to (1, 1)
//! - speed ramp floor is 75 ms
//!
//! Food placement is deterministic (xorshift64*, fixed seed) so tests and the
//! shell are reproducible; this is not a security or statistical context.

mod logic;
pub mod state;

pub use state::*;
