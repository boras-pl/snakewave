//! Integration tests for the headless game core: movement, collisions, eating
//! food, speed ramp and food placement.

use game_core::{Dir, GRID, Game, INITIAL_SPEED_MS, MIN_SPEED_MS, Status};

/// Initial spawn: snake length 3, head in center, direction right.
#[test]
fn initial_spawn() {
    let game = Game::new(0);
    assert_eq!(game.snake.len(), 3);
    assert_eq!(game.snake[0], (10, 10));
    assert_eq!(game.dir, Dir::Right);
    assert_eq!(game.pending_dir, Dir::Right);
    assert_eq!(game.score, 0);
    assert_eq!(game.speed_ms, INITIAL_SPEED_MS);
    assert_eq!(game.best, 0);
    assert_eq!(game.status, Status::Ready);
    // food never on the spawn snake
    assert!(!game.snake.contains(&game.food));
}

/// Movement: head moves in the current direction each tick, tail recedes.
#[test]
fn movement_head_moves_tail_recedes() {
    let mut game = Game::new(0);
    game.status = Status::Playing;
    game.food = (0, 0); // far away, not on any snake cell

    game.tick(150);
    assert_eq!(game.snake[0], (11, 10));
    assert_eq!(game.snake.len(), 3); // tail recedes, no grow
    game.tick(150);
    assert_eq!(game.snake[0], (12, 10));
    assert_eq!(game.snake[1], (11, 10));
    assert_eq!(game.snake[2], (10, 10));
}

/// 180° turn rejected.
#[test]
fn rejects_180_turn() {
    let mut game = Game::new(0);
    game.status = Status::Playing;

    game.set_dir(Dir::Left); // 180° from Right
    game.tick(150);
    assert_eq!(game.dir, Dir::Right);
    assert_eq!(game.pending_dir, Dir::Right);
    assert_eq!(game.snake[0], (11, 10)); // still moving right
}

/// Same-direction turns are a no-op.
#[test]
fn same_direction_no_op() {
    let mut game = Game::new(0);
    game.status = Status::Playing;
    game.pending_dir = Dir::Right;

    game.set_dir(Dir::Right);
    assert_eq!(game.pending_dir, Dir::Right);
}

/// Wall collision → status Over.
#[test]
fn wall_collision_ends_game() {
    let mut game = Game::new(0);
    game.status = Status::Playing;
    // snake near the right edge
    game.snake = vec![(19, 10), (18, 10), (17, 10)];
    game.dir = Dir::Right;
    game.pending_dir = Dir::Right;
    game.food = (0, 0);

    game.tick(150);
    assert_eq!(game.status, Status::Over);
}

/// Self collision → status Over.
#[test]
fn self_collision_ends_game() {
    let mut game = Game::new(0);
    game.status = Status::Playing;
    // hook-shaped snake: head about to step into a body cell
    game.snake = vec![(5, 5), (5, 6), (4, 6), (4, 5), (4, 4), (5, 4)];
    game.dir = Dir::Left;
    game.pending_dir = Dir::Left;
    game.food = (0, 0);

    game.tick(150);
    assert_eq!(game.status, Status::Over);
}

/// Eating food: snake grows, score += 10, new food on a free cell.
#[test]
fn eating_food_grows_scores_respawns_free_food() {
    let mut game = Game::new(0);
    game.status = Status::Playing;
    game.food = (11, 10); // directly ahead of the head

    game.tick(150);
    assert_eq!(game.score, 10);
    assert_eq!(game.snake.len(), 4); // grew by 1
    assert!(!game.snake.contains(&game.food));
    assert!(game.food.0 >= 0 && game.food.0 < GRID && game.food.1 >= 0 && game.food.1 < GRID);
}

/// Speed ramp: decreases on eat, never below the 75 ms floor.
#[test]
fn speed_ramps_down_to_floor() {
    let mut game = Game::new(0);
    game.status = Status::Playing;
    // Rebuild the snake each iteration so it always has room ahead; only the
    // ramp/score/status properties are asserted.
    for i in 0..30 {
        let head_x = 3 + (i % 14); // 3..=16, +1 stays < GRID
        game.snake = vec![(head_x, 2), (head_x - 1, 2), (head_x - 2, 2)];
        game.dir = Dir::Right;
        game.pending_dir = Dir::Right;
        game.food = (head_x + 1, 2);
        game.tick(150);
        assert!(
            game.speed_ms >= MIN_SPEED_MS,
            "speed must never go below the floor"
        );
    }
    assert_eq!(game.score, 300, "30 eats at +10 each");
    assert!(
        game.speed_ms < INITIAL_SPEED_MS,
        "speed should have ramped down"
    );
    assert_eq!(
        game.speed_ms, MIN_SPEED_MS,
        "after many eats the floor is pinned"
    );
}

/// Food placement never lands on the snake.
#[test]
fn food_never_on_snake_after_reset_and_eat() {
    let mut game = Game::new(0);
    game.reset();
    assert!(!game.snake.contains(&game.food));

    // eat-respawn never lands on the snake either
    game.status = Status::Playing;
    game.food = (11, 10);
    game.tick(150);
    assert!(!game.snake.contains(&game.food));
    assert!(game.food.0 >= 0 && game.food.0 < GRID && game.food.1 >= 0 && game.food.1 < GRID);
}
