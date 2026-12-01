# Snakewave

A single-player Snake game written in Rust and rendered with
[ggez](https://ggez.rs/). The game is a faithful, polished take on the classic
loop — eat food to grow, avoid walls and your own tail, and keep your best
score on the shelf.

![Snakewave in-game](screenshots/Snakewave.png)

*Game in progress — HUD (brand, score, best), 20×20 grid, glowing snake,
cherry food.*

## Features

- **Classic gameplay** — 20×20 grid, 3-segment spawn, 180° turns rejected,
  wall and self collision end the game, food always on a free cell.
- **Score and best score** — score per eaten food, best score persisted across
  launches (see [Configuration](#configuration)).
- **Difficulty ramp** — moves speed up from 150 ms down to a 75 ms floor.
- **Polished presentation** — gradient texts, soft glow effects, particle
  bursts, screen shake, food pulse, head/food glow sprites, bobbing brand
  header, animated overlay button.
- **Responsive layout** — the scene renders at 960×1140 and scales/centers to
  fit any window (letterboxed, aspect preserved).
- **Keyboard + mouse + touch** — see [Controls](#controls).

## Screenshots

The screenshot above is taken from a live game session
([`screenshots/Snakewave.png`](screenshots/Snakewave.png)). It shows the
header (brand + SCORE/BEST tiles), the 20×20 grid, the snake with head glow
and the cherry food.

## Requirements

- **Linux** (verified on Wayland; X11 also works)
- A Rust toolchain — pinned to **1.100.0** by [`rust-toolchain.toml`](rust-toolchain.toml)
  (`rustup` will select it automatically)
- A C compiler and `pkg-config`
- Wayland development headers (`libwayland-dev`) for the Wayland session
  (X11 works with an X11/GLX stack)

Other platforms are untested and not currently supported.

## Build

```sh
cargo build --release
```

This produces a stripped release binary at `target/release/snakewave`
(~9.6 MB). The release profile uses thin LTO and `codegen-units = 1`.
For a packaged artifact (binary + this README in a tarball):

```sh
scripts/package.sh
# → dist/snakewave-<version>-linux-<arch>.tar.gz
```

## Run

```sh
./target/release/snakewave
```

or equivalently `cargo run --release` from the repository root.

## Controls

| Input | Action |
|-------|--------|
| Arrow keys / WASD | Move the snake |
| Space / Enter | Start, pause, resume |
| R | Restart |
| Esc | Quit |
| Mouse hover + click | Activate the Start / Resume / Play Again button |
| Touch tap | Start / pause / resume |
| Touch swipe | Move the snake |

On the ready screen, arrows/WASD auto-start the game.

## Configuration

The only runtime file is the best score, written to
**`~/.config/snakewave/best.json`** (JSON, atomic write via temp file + rename).
Reads are tolerant — a missing or invalid file yields `0`, and the game keeps
running either way. No other configuration is required.

## Development

```sh
cargo test --workspace      # 41 tests (game_core + snakewave)
cargo clippy --all-targets  # 0 warnings
cargo fmt --check           # clean
```

### Project structure

```
crates/
  game_core/   Headless game logic — no window, no I/O, no clock.
               Pure state + rules (movement, collisions, food, scoring,
               speed ramp, best-score tracking).
  snakewave/   The app shell — window, input, animation state, rendering,
               best-score persistence.
scripts/
  package.sh   Build + package the release tarball.
screenshots/
  Snakewave.png
```

`game_core` is deliberately decoupled from the window and I/O so the rules
are testable in isolation; `snakewave` owns everything platform-specific.

## Known limitations

- Linux builds are verified; other platforms are untested.
- No CI or installer packaging is included — the build is a plain
  `cargo build --release` plus the tarball script above.
- High-DPI displays are unverified — the layout is internally consistent
  (physical pixels), but it has only been tested on a 1× display.

## License

Snakewave is dual-licensed under either
[Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.

The bundled release binary (via `scripts/package.sh`) ships `README.md` and
both license texts alongside the executable. Third-party dependencies keep
their own licenses — see their crate listings in
[`Cargo.toml`](crates/snakewave/Cargo.toml) and the upstream crates.
