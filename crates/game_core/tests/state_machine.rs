//! Integration tests for the state machine and best-score logic.

use game_core::{Dir, Game, INITIAL_SPEED_MS, Status};

/// Pause: playing → paused; movement does not advance the tick.
#[test]
fn pause_stops_movement() {
    let mut game = Game::new(0);
    game.start();
    game.food = (0, 0); // off-snake

    game.tick(150); // Playing: moves
    assert_eq!(game.snake[0], (11, 10));

    game.toggle_pause();
    assert_eq!(game.status, Status::Paused);
    let head_before = game.snake[0];
    game.tick(10_000); // big delta — must not move while Paused
    assert_eq!(game.snake[0], head_before);

    game.toggle_pause(); // resume
    assert_eq!(game.status, Status::Playing);
    game.tick(150);
    assert_eq!(game.snake[0], (12, 10));

    // pause is a no-op in Ready/Over
    let mut game = Game::new(0);
    game.toggle_pause();
    assert_eq!(game.status, Status::Ready);
    game.status = Status::Over;
    game.toggle_pause();
    assert_eq!(game.status, Status::Over);
}

/// Restart (R): resets snake/score/speed/food, status playing.
#[test]
fn restart_resets_to_clean_playing_state() {
    let mut game = Game::new(0);
    game.start();
    game.food = (11, 10);
    game.tick(150); // eat
    assert_eq!(game.score, 10);
    assert!(game.snake.len() > 3);

    game.restart();
    assert_eq!(game.status, Status::Playing);
    assert_eq!(game.snake.len(), 3);
    assert_eq!(game.snake[0], (10, 10));
    assert_eq!(game.score, 0);
    assert_eq!(game.speed_ms, INITIAL_SPEED_MS);
    assert!(!game.snake.contains(&game.food));
}

/// Best-score logic: only updates when score > best at game over;
/// `should_persist` captures the new-best flag at the Over transition.
#[test]
fn best_score_updates_only_when_new_best() {
    // case 1: new best — score outruns old best, best is updated at Over
    let mut game = Game::new(0);
    game.start();
    game.score = 10;
    game.snake = vec![(19, 10), (18, 10), (17, 10)];
    game.food = (0, 0);
    game.tick(150);
    assert_eq!(game.status, Status::Over);
    assert_eq!(game.best, 10);
    assert!(game.should_persist());

    // restart preserves the updated best
    game.restart();
    assert_eq!(game.best, 10);
    assert!(!game.should_persist());

    // case 2: no new best — score below/equal to old best, best unchanged
    let mut game = Game::new(50);
    game.start();
    game.score = 10;
    game.snake = vec![(19, 10), (18, 10), (17, 10)];
    game.food = (0, 0);
    game.tick(150);
    assert_eq!(game.status, Status::Over);
    assert_eq!(game.best, 50);
    assert!(!game.should_persist());

    // case 3: score equal to best — not a new best (strict >)
    let mut game = Game::new(10);
    game.start();
    game.score = 10;
    game.snake = vec![(19, 10), (18, 10), (17, 10)];
    game.food = (0, 0);
    game.tick(150);
    assert_eq!(game.best, 10);
    assert!(!game.should_persist());
}

/// Game over only on collision — never on food eat.
#[test]
fn eating_food_never_ends_the_game() {
    let mut game = Game::new(0);
    game.start();
    game.food = (11, 10); // directly ahead of head
    game.tick(150);
    assert_eq!(game.score, 10);
    assert_eq!(game.status, Status::Playing);
    assert!(game.snake.len() > 3); // grew
}

/// After game over, restart (R) and start both restart from a clean state.
#[test]
fn restart_and_start_from_over_restart_cleanly() {
    // R (restart) from Over
    let mut game = Game::new(7);
    game.start();
    game.snake = vec![(19, 10), (18, 10), (17, 10)];
    game.dir = Dir::Right;
    game.pending_dir = Dir::Right;
    game.food = (0, 0);
    game.tick(150);
    assert_eq!(game.status, Status::Over);

    game.restart();
    assert_eq!(game.status, Status::Playing);
    assert_eq!(game.snake.len(), 3);
    assert_eq!(game.snake[0], (10, 10));
    assert_eq!(game.score, 0);
    assert_eq!(game.speed_ms, INITIAL_SPEED_MS);
    assert!(!game.snake.contains(&game.food));
    assert_eq!(game.best, 7, "best preserved across restart");

    // start from Over (same clean-state outcome)
    let mut game = Game::new(0);
    game.start();
    game.snake = vec![(19, 10), (18, 10), (17, 10)];
    game.dir = Dir::Right;
    game.pending_dir = Dir::Right;
    game.food = (0, 0);
    game.tick(150);
    assert_eq!(game.status, Status::Over);

    game.start();
    assert_eq!(game.status, Status::Playing);
    assert_eq!(game.snake.len(), 3);
    assert_eq!(game.score, 0);
    assert_eq!(game.speed_ms, INITIAL_SPEED_MS);
}

/// start() resumes from Paused without resetting (start only resets on
/// Ready/Over).
#[test]
fn start_from_paused_resumes_without_reset() {
    let mut game = Game::new(0);
    game.start();
    game.food = (0, 0);
    game.tick(150);
    let head = game.snake[0];
    game.toggle_pause();
    game.start(); // Paused → Playing (no reset)
    assert_eq!(game.status, Status::Playing);
    assert_eq!(game.snake[0], head, "no reset: head untouched");
    assert_eq!(game.score, 0, "no reset: score untouched");

    // start() from Playing is a no-op
    game.start();
    assert_eq!(game.snake[0], head);
}
