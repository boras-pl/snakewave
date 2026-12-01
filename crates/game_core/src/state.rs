//! Data types and constants for the headless game core.
//!
//! `Game` is intentionally plain and publicly readable so the ggez shell can
//! render it, and so integration tests can construct and inspect states
//! directly.

/// Grid is 20x20.
pub const GRID: i32 = 20;

/// Fixed 3-segment spawn: head at (10,10) moving right.
pub const INITIAL_SPEED_MS: u64 = 150;
/// Floor for the speed ramp (never faster than 75 ms per move).
pub const MIN_SPEED_MS: u64 = 75;
/// Speed decrease per eaten food.
pub const SPEED_RAMP_STEP_MS: u64 = 4;
/// Score per eaten food.
pub const SCORE_PER_FOOD: u32 = 10;

/// Direction the snake faces. Grid origin is top-left, y grows downward
/// (right is `{ x: 1, y: 0 }`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    /// `(x, y)` grid delta for this direction.
    pub fn vector(self) -> (i32, i32) {
        match self {
            Dir::Up => (0, -1),
            Dir::Down => (0, 1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }

    /// The direction 180° away.
    pub fn opposite(self) -> Dir {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }
}

/// Game phase. Status transitions: Ready→Playing via `start()`,
/// Playing↔Paused via `toggle_pause()`, Over→Playing via `restart()`/`start()`.
/// Wall/self collision sets `Over`; best-score logic lives in the transitions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Ready,
    Playing,
    Paused,
    Over,
}

/// Headless game state. `snake` is head-first; `dir` is the last *applied*
/// direction, `pending_dir` the next queued turn.
///
/// The struct fields are public so the shell can render without a copy and so
/// tests can set up specific states. Iteration/mutation of `snake`/`food` by
/// the shell is the shell's responsibility, not the core's.
#[derive(Clone, Debug)]
pub struct Game {
    /// Head-first list of (x, y) cells.
    pub snake: Vec<(i32, i32)>,
    /// Direction the snake is moving (last applied, not queued).
    pub dir: Dir,
    /// Queued direction waiting to be applied on the next move.
    pub pending_dir: Dir,
    /// (x, y) cell of the food.
    pub food: (i32, i32),
    pub score: u32,
    pub best: u32,
    pub status: Status,
    /// Milliseconds between moves (150 initially, 75 floor).
    pub speed_ms: u64,
    /// Accumulated time toward the next move. Not public on purpose: the
    /// shell should drive it via `tick(dt_ms)`, not set it directly.
    pub(crate) accumulator_ms: u64,
    /// Deterministic xorshift64* state (fixed seed, no entropy source) —
    /// makes food placement reproducible. Not render-facing.
    pub(crate) rng_state: u64,
    /// Set when this game over produced a new best (score > best at the
    /// transition). Internal — the shell reads it via `should_persist()`.
    pub(crate) new_best_at_over: bool,
}

impl Game {
    /// 3-segment spawn at (10,10)/(9,10)/(8,10) moving right, speed 150 ms,
    /// status Ready, food on a free cell. `best` is carried over unchanged.
    pub fn new(best: u32) -> Game {
        let mut game = Game {
            snake: vec![(10, 10), (9, 10), (8, 10)],
            dir: Dir::Right,
            pending_dir: Dir::Right,
            food: (0, 0), // overwritten by place_food below
            score: 0,
            best,
            status: Status::Ready,
            speed_ms: INITIAL_SPEED_MS,
            accumulator_ms: 0,
            rng_state: 0x9E37_79B9_7F4A_7C15,
            new_best_at_over: false,
        };
        game.place_food();
        game
    }

    /// Fresh state, preserving `best` and `status`. Callers — `start()` and
    /// `restart()` — set the status they want after resetting.
    pub fn reset(&mut self) {
        self.snake = vec![(10, 10), (9, 10), (8, 10)];
        self.dir = Dir::Right;
        self.pending_dir = Dir::Right;
        self.score = 0;
        self.speed_ms = INITIAL_SPEED_MS;
        self.accumulator_ms = 0;
        self.new_best_at_over = false;
        self.place_food();
    }
}
