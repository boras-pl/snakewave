//! Pure step functions for the headless game core.
//!
//! Everything here is deterministic and side-effect free: no clock, no file
//! system, no ggez. State changes only through `tick`, `set_dir`, `reset`
//! and `Game::new`.

use crate::state::{Dir, GRID, Game, MIN_SPEED_MS, SCORE_PER_FOOD, SPEED_RAMP_STEP_MS, Status};

impl Game {
    /// Accept a queued turn:
    /// - rejected in 180° (relative to the *applied* `dir`)
    /// - same-direction is a no-op
    /// - only applies in Ready / Playing / Paused
    ///
    /// The queued direction takes effect on the next move (see `tick`).
    pub fn set_dir(&mut self, dir: Dir) {
        if !matches!(
            self.status,
            Status::Ready | Status::Playing | Status::Paused
        ) {
            return;
        }
        if dir == self.dir.opposite() {
            return; // 180° turn — reject
        }
        if dir == self.dir {
            return; // same direction — no-op
        }
        self.pending_dir = dir;
    }

    /// Advance game time by `dt_ms`. At most one move per call. No-op unless
    /// status is Playing.
    ///
    /// When the accumulator reaches `speed_ms`, one move is applied: the head
    /// steps along `pending_dir`, wall/self collision sets the status to Over
    /// and stops the game, food eaten grows the snake, adds score and ramps
    /// speed down to the 75 ms floor; otherwise the tail recedes.
    pub fn tick(&mut self, dt_ms: u64) {
        if self.status != Status::Playing {
            return;
        }
        self.accumulator_ms = self.accumulator_ms.saturating_add(dt_ms);
        if self.accumulator_ms < self.speed_ms {
            return;
        }
        self.accumulator_ms -= self.speed_ms;
        self.step();
    }

    /// Start the game: no-op if Playing; Ready/Over resets to a fresh
    /// 3-segment state and sets Playing; Paused resumes and sets Playing.
    pub fn start(&mut self) {
        match self.status {
            Status::Playing => {}
            Status::Ready | Status::Over => {
                self.reset();
                self.status = Status::Playing;
            }
            Status::Paused => {
                self.status = Status::Playing;
            }
        }
    }

    /// Restart from any status: R always resets to a fresh state and sets
    /// Playing.
    pub fn restart(&mut self) {
        self.reset();
        self.status = Status::Playing;
    }

    /// Toggle between Playing and Paused. No-op otherwise.
    pub fn toggle_pause(&mut self) {
        match self.status {
            Status::Playing => self.status = Status::Paused,
            Status::Paused => self.status = Status::Playing,
            _ => {}
        }
    }

    /// `true` when the most recent game over produced a new best score
    /// (score > best, captured at the Over transition). The persistence write
    /// itself lives in `snakewave`.
    pub fn should_persist(&self) -> bool {
        self.new_best_at_over
    }

    /// Sets status to Over and, if this game over produced a new best,
    /// records it: `best` is updated immediately (the shell writes it after
    /// the transition, via `should_persist()`).
    fn game_over(&mut self) {
        let new_best = self.score > self.best;
        if new_best {
            self.best = self.score;
        }
        self.new_best_at_over = new_best;
        self.status = Status::Over;
    }

    fn step(&mut self) {
        self.dir = self.pending_dir;
        let (dx, dy) = self.dir.vector();
        let head = (self.snake[0].0 + dx, self.snake[0].1 + dy);

        // Wall collision
        if head.0 < 0 || head.1 < 0 || head.0 >= GRID || head.1 >= GRID {
            self.game_over();
            return;
        }
        // Self collision: includes the tail segment, checked before the tail
        // recedes
        if self.snake.contains(&head) {
            self.game_over();
            return;
        }

        self.snake.insert(0, head);

        if head == self.food {
            self.score += SCORE_PER_FOOD;
            self.speed_ms = self
                .speed_ms
                .saturating_sub(SPEED_RAMP_STEP_MS)
                .max(MIN_SPEED_MS);
            self.place_food();
        } else {
            self.snake.pop();
        }
    }

    /// Deterministic food placement: a uniformly chosen free cell (deterministic
    /// xorshift64*, fixed seed). On a full board (no free cells), falls back to
    /// `(1, 1)` — the documented never-panic fallback.
    /// This is not a real success state: a full board means a near-certain game
    /// over; the game must not panic, though.
    pub(crate) fn place_food(&mut self) {
        let mut free: Vec<(i32, i32)> = Vec::new();
        for y in 0..GRID {
            for x in 0..GRID {
                if !self.snake.contains(&(x, y)) {
                    free.push((x, y));
                }
            }
        }
        if free.is_empty() {
            self.food = (1, 1);
            return;
        }
        let idx = (self.next_rand() % free.len() as u64) as usize;
        self.food = free[idx];
    }

    /// xorshift64* — deterministic, fixed seed, no entropy source.
    fn next_rand(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

#[cfg(test)]
mod full_board_fallback_tests {
    //! The (1,1) never-panic fallback lives here because it is unreachable
    //! through the public API: `reset()` rebuilds the snake before placing
    //! food, so a full board can only exist transiently at the moment food
    //! placement runs.
    use super::*;
    use crate::state::GRID;

    #[test]
    fn full_board_falls_back_to_documented_cell_without_panic() {
        let mut game = Game::new(0);
        game.snake = (0..GRID)
            .flat_map(|y| (0..GRID).map(move |x| (x, y)))
            .collect();
        assert_eq!(game.snake.len(), 400);
        game.place_food();
        assert_eq!(game.food, (1, 1));
    }
}
