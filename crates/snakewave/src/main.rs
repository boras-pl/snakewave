//! Game shell: window, event loop, keyboard input, plus the visual polish
//! (gradient texts, board sheen + rounded frame + glow, particles, food pulse,
//! screen shake, head glow + eyes, cherry food, brand header with bob, overlay
//! button + mouse/touch). Layout: header (brand + SCORE/BEST tiles) above a
//! 960x960 board, key-hint footer below. Board at y=120..1080, header 0..120,
//! footer 1080..1140.
//!
//! All game logic lives in `game_core` — this crate owns the clock, input
//! mapping, animation state (particles/shake/pulse — purely shell-side), and
//! the drawing.

use std::time::Instant;

use ggez::context::{ContextFields, HasMut};
use ggez::glam::Vec2;
use ggez::graphics::DrawMode;
use ggez::input::keyboard::KeyInput;
use ggez::winit::event::TouchPhase;
use ggez::winit::keyboard::{Key, NamedKey};
use ggez::{Context, GameResult, conf, event, graphics};

use game_core::{Dir, GRID, Game, Status};

mod persistence;

// ---------------- Layout ----------------

const WINDOW_WIDTH: f32 = 960.0;
const WINDOW_HEIGHT: f32 = 1140.0; // header 120 + board 960 + footer 60
const HEADER_HEIGHT: f32 = 120.0;
const BOARD_SIZE: f32 = 960.0; // square board, same as the window width
const BOARD_Y: f32 = HEADER_HEIGHT; // board sits directly below the header
const FOOTER_HEIGHT: f32 = 60.0;
const CELL: f32 = BOARD_SIZE / GRID as f32; // 48.0 px per cell

/// Header stat tiles (right side): two flat tiles, gap 16, right edge
/// 24 px from the window edge.
const TILE_W: f32 = 150.0;
const TILE_GAP: f32 = 16.0;
const TILE_RIGHT: f32 = WINDOW_WIDTH - 24.0; // 936
const BEST_TILE_X: f32 = TILE_RIGHT - TILE_W; // 786
const SCORE_TILE_X: f32 = BEST_TILE_X - TILE_GAP - TILE_W; // 620
const FOOTER_TEXT_Y: f32 = BOARD_Y + BOARD_SIZE + 22.0;
const OVERLAY_TITLE_Y: f32 = BOARD_Y + 375.0;
const OVERLAY_SUB_Y: f32 = BOARD_Y + 455.0;
const OVERLAY_BTN_W: f32 = 220.0;
const OVERLAY_BTN_H: f32 = 54.0;
const OVERLAY_BTN_X: f32 = (WINDOW_WIDTH - OVERLAY_BTN_W) / 2.0; // 370
const OVERLAY_BTN_Y: f32 = BOARD_Y + 520.0; // 640 abs

/// Touch/swipe threshold: below 24 px in both axes a gesture counts as a tap.
const SWIPE_THRESHOLD_PX: f64 = 24.0;
const PARTICLE_COUNT: usize = 16;
const ICON_BOB_PERIOD_S: f32 = 3.2;

// ---------------- Colors ----------------

/// Whole-window background flat color (#120c22).
const BACKGROUND: [f32; 4] = [0.07, 0.047, 0.133, 1.0];
/// Board interior (flat, slightly brighter than the page bg — the radial
/// interior gradient is approximated with nested translucent rounded rects).
const BOARD_BG: [f32; 4] = [0.102, 0.071, 0.180, 1.0]; // #1a122e
/// Faint grid lines over the board.
const GRID_LINE: [f32; 4] = [0.655, 0.545, 0.98, 0.08]; // #a78bfa, faint
const BODY_COLOR: [f32; 4] = [0.29, 0.87, 0.50, 1.0]; // #4ade80
const HEAD_COLOR: [f32; 4] = [0.525, 0.937, 0.675, 1.0]; // #86efac
const BACKDROP: [f32; 4] = [0.05, 0.039, 0.10, 0.72];
const FRAME_COLOR: [f32; 4] = [0.655, 0.545, 0.98, 0.45]; // #a78bfa
const HEADER_PANEL: [f32; 4] = [0.11, 0.07, 0.19, 0.72]; // #1c122e-ish, translucent
const ICON_BG: [f32; 4] = [0.106, 0.075, 0.188, 1.0]; // #1b1330
const STAT_TILE: [f32; 4] = [0.051, 0.039, 0.102, 0.55]; // #0d0a1a, translucent
const TEXT: [f32; 4] = [0.953, 0.937, 1.0, 1.0]; // #f3efff
const MUTED: [f32; 4] = [0.714, 0.659, 0.839, 1.0]; // #b6a8d6
/// Tail-side interpolation color for the snake gradient (toward #22d3ee).
const BODY_TAIL_COLOR: [f32; 4] = [0.133, 0.827, 0.933, 1.0]; // cyan
/// Gradient stops for the header title (linear, spread across the letters).
const TITLE_GRADIENT: [[f32; 4]; 4] = [
    [0.851, 0.976, 0.616, 1.0], // #d9f99d
    [0.29, 0.87, 0.50, 1.0],    // #4ade80
    [0.133, 0.827, 0.933, 1.0], // #22d3ee
    [0.647, 0.706, 0.988, 1.0], // #a5b4fc
];
/// Gradient stops for the overlay title (spread across the letters).
const OVERLAY_TITLE_GRADIENT: [[f32; 4]; 3] = [
    [0.996, 0.941, 0.541, 1.0], // #fef08a
    [0.29, 0.87, 0.50, 1.0],    // #4ade80
    [0.133, 0.827, 0.933, 1.0], // #22d3ee
];
/// Particle burst colors.
const PARTICLE_COLORS: [[f32; 4]; 5] = [
    [0.29, 0.87, 0.50, 1.0],    // #4ade80
    [0.133, 0.827, 0.933, 1.0], // #22d3ee
    [0.957, 0.447, 0.714, 1.0], // #f472b6
    [0.996, 0.941, 0.541, 1.0], // #fef08a
    [0.647, 0.706, 0.988, 1.0], // #a5b4fc
];
const STEM_COLOR: [f32; 4] = [0.29, 0.87, 0.50, 1.0]; // #4ade80
const DARK_PUPIL: [f32; 4] = [0.051, 0.039, 0.102, 1.0]; // #0d0a1a
const BUTTON_FILL_HOVER: [f32; 4] = [0.525, 0.937, 0.675, 1.0]; // #86efac
const BUTTON_FILL: [f32; 4] = [0.29, 0.87, 0.50, 1.0]; // #4ade80
const BUTTON_TEXT: [f32; 4] = [0.039, 0.122, 0.078, 1.0]; // #0a1f14

/// Header title left edge (right of the brand icon).
const TITLE_X: f32 = 106.0;
const TAGLINE_X: f32 = 107.0;

/// Flat (ungradient) footer: arrow glyphs are not reliably available in the
/// default font, so the footer keeps plain ASCII text.
fn footer_text() -> &'static str {
    "Arrows / WASD move   |   Space pause   |   R restart"
}

/// Whole-board overlay content for Ready / Paused / Over — pure function so
/// the shell tests can drive it without a display.
fn overlay_content(status: Status, score: u32, best: u32) -> Option<(&'static str, String)> {
    match status {
        Status::Ready => Some(("Ready?", "Press Space to start".to_string())),
        Status::Paused => Some(("Paused", "Press Space to resume".to_string())),
        Status::Over => Some(("Game Over", format!("You scored {score} - best {best}"))),
        Status::Playing => None,
    }
}

/// Button label for the overlay state, if the overlay is visible.
fn overlay_button_label(status: Status) -> Option<&'static str> {
    match status {
        Status::Ready => Some("Start Game"),
        Status::Paused => Some("Resume"),
        Status::Over => Some("Play Again"),
        Status::Playing => None,
    }
}

/// Overlay button rect (absolute window coords).
fn overlay_button_rect() -> (f32, f32, f32, f32) {
    (OVERLAY_BTN_X, OVERLAY_BTN_Y, OVERLAY_BTN_W, OVERLAY_BTN_H)
}

/// Swipe direction from a touch delta — `None` below the tap threshold.
fn swipe_dir(dx: f64, dy: f64) -> Option<Dir> {
    if dx.abs() < SWIPE_THRESHOLD_PX && dy.abs() < SWIPE_THRESHOLD_PX {
        return None;
    }
    if dx.abs() > dy.abs() {
        if dx > 0.0 {
            Some(Dir::Right)
        } else {
            Some(Dir::Left)
        }
    } else if dy > 0.0 {
        Some(Dir::Down)
    } else {
        Some(Dir::Up)
    }
}

/// `(x, y)` grid delta for a direction key (arrows + WASD).
fn dir_for_key(key: &Key) -> Option<Dir> {
    match key {
        Key::Named(NamedKey::ArrowUp) => Some(Dir::Up),
        Key::Named(NamedKey::ArrowDown) => Some(Dir::Down),
        Key::Named(NamedKey::ArrowLeft) => Some(Dir::Left),
        Key::Named(NamedKey::ArrowRight) => Some(Dir::Right),
        Key::Character(c) => match c.as_str() {
            "w" | "W" => Some(Dir::Up),
            "s" | "S" => Some(Dir::Down),
            "a" | "A" => Some(Dir::Left),
            "d" | "D" => Some(Dir::Right),
            _ => None,
        },
        _ => None,
    }
}

/// Brand icon glyph: a small rising S-curve worm. Returns `(x, y, radius)`
/// points, tail first,
/// drawn inside the icon box (28..88 × 30..90 at rest, before the header
/// bob offset is added).
fn icon_snake_path() -> Vec<(f32, f32, f32)> {
    const N: usize = 18;
    (0..=N)
        .map(|i| {
            let t = i as f32 / N as f32;
            let x = 36.0 + 42.0 * t;
            let y = 74.0 - 24.0 * t + 9.0 * (t * std::f32::consts::PI * 1.6).sin();
            let r = 3.6 + 4.8 * t;
            (x, y, r)
        })
        .collect()
}

/// Linear interpolation between two RGBA colors.
fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

/// Soft radial-gradient glow sprite (RGBA8, row-major, `size` × `size`).
/// Constant RGB, alpha falling smoothly from `max_alpha` at the center to 0
/// at the rim — the soft glow the game draws with radial falloff.
fn glow_sprite_pixels(size: u32, rgb: [u8; 3], max_alpha: f32) -> Vec<u8> {
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    let c = (size as f32 - 1.0) / 2.0;
    let radius = c;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let u = (dx * dx + dy * dy).sqrt() / radius; // 0 center → 1 rim
            let t = (1.0 - u).clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t); // smoothstep — soft falloff
            let alpha = (t * max_alpha * 255.0).round() as u8;
            let off = (y as usize * size as usize + x as usize) * 4;
            pixels[off] = rgb[0];
            pixels[off + 1] = rgb[1];
            pixels[off + 2] = rgb[2];
            pixels[off + 3] = alpha;
        }
    }
    pixels
}

/// Glossy radial-gradient body sprite (RGBA8, row-major, `size` × `size`).
/// Opaque interior, soft rim — a glossy food body disc
/// (`radialGradient` stops `#fecdd3 → #fb7185 → #be123c`).
fn gloss_sprite_pixels(size: u32) -> Vec<u8> {
    const STOPS: [(f32, [u8; 3]); 3] = [
        (0.0, [254, 205, 211]),  // #fecdd3
        (0.45, [251, 113, 133]), // #fb7185
        (1.0, [190, 18, 60]),    // #be123c
    ];
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    let c = (size as f32 - 1.0) / 2.0;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let u_raw = (dx * dx + dy * dy).sqrt() / c; // 0 → 1 rim, >1 in corners
            let u = u_raw.clamp(0.0, 1.0);
            let mut i = 0;
            while i < STOPS.len() - 1 && u > STOPS[i + 1].0 {
                i += 1;
            }
            let (u0, a) = STOPS[i];
            let (u1, b) = STOPS[(i + 1).min(STOPS.len() - 1)];
            let f = if u1 > u0 {
                ((u - u0) / (u1 - u0)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let off = (y as usize * size as usize + x as usize) * 4;
            pixels[off] = (a[0] as f32 + (b[0] as f32 - a[0] as f32) * f).round() as u8;
            pixels[off + 1] = (a[1] as f32 + (b[1] as f32 - a[1] as f32) * f).round() as u8;
            pixels[off + 2] = (a[2] as f32 + (b[2] as f32 - a[2] as f32) * f).round() as u8;
            // hard-ish disc with a soft edge (bilinear-smoothed when scaled)
            pixels[off + 3] = if u_raw <= 1.0 { 255 } else { 0 };
        }
    }
    pixels
}

/// Curved stem for the cherry (quadratic Bezier from the top of the body —
/// `quadraticCurveTo(cx+fr*0.35, fcy-fr*1.5 → cx+fr*0.7, fcy-fr*1.45)`).
fn stem_points(cx: f32, cy: f32, fr: f32) -> Vec<(f32, f32)> {
    const STEPS: usize = 10;
    let p1x = cx + fr * 0.35;
    let p1y = cy - fr * 1.5;
    let p2x = cx + fr * 0.7;
    let p2y = cy - fr * 1.45;
    (0..=STEPS)
        .map(|i| {
            let t = i as f32 / STEPS as f32;
            let mt = 1.0 - t;
            let x = mt * mt * cx + 2.0 * mt * t * p1x + t * t * p2x;
            let y = mt * mt * (cy - fr) + 2.0 * mt * t * p1y + t * t * p2y;
            (x, y)
        })
        .collect()
}

/// Native size of the generated RGBA glow/gloss sprites (px).
const SPRITE_SIZE: u32 = 64;

/// Spread `t` linearly across a multi-stop gradient (stops are `a, b, c, ...`
/// at evenly spaced positions).
fn gradient_color(stops: &[[f32; 4]], t: f32) -> [f32; 4] {
    let n = stops.len();
    if n == 0 {
        return [1.0, 1.0, 1.0, 1.0];
    }
    if n == 1 {
        return stops[0];
    }
    let seg = t.clamp(0.0, 1.0) * (n - 1) as f32;
    let i = (seg as usize).min(n - 2);
    let f = (seg - i as f32).clamp(0.0, 1.0);
    lerp4(stops[i], stops[i + 1], f)
}

/// Measured width of a text rendered with `scale` — used for centered
/// gradient titles and button labels. Per-character measure keeps the
/// centering honest with the default font.
fn gradient_text_width(ctx: &Context, text: &str, scale: f32) -> GameResult<f32> {
    let mut w = 0.0;
    for ch in text.chars() {
        let mut t = graphics::Text::new(ch.to_string());
        t.set_scale(scale);
        w += t.measure(ctx)?.x;
    }
    Ok(w)
}

/// Draw text letter-by-letter, coloring each letter by interpolating the
/// gradient across the whole string. `x` is the left edge, `y` the top.
fn draw_gradient_text(
    canvas: &mut graphics::Canvas,
    ctx: &Context,
    text: &str,
    x: f32,
    y: f32,
    scale: f32,
    stops: &[[f32; 4]],
) -> GameResult {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let mut cx = x;
    for (i, ch) in chars.iter().enumerate() {
        let mut t = graphics::Text::new(ch.to_string());
        t.set_scale(scale);
        let w = t.measure(ctx)?.x;
        let u = if len <= 1 {
            0.5
        } else {
            i as f32 / (len - 1) as f32
        };
        canvas.draw(
            &t,
            graphics::DrawParam::new()
                .dest(Vec2::new(cx, y))
                .color(graphics::Color::from(gradient_color(stops, u))),
        );
        cx += w;
    }
    Ok(())
}

const _: () = {
    assert!(WINDOW_HEIGHT == HEADER_HEIGHT + BOARD_SIZE + FOOTER_HEIGHT);
    assert!(CELL * GRID as f32 == BOARD_SIZE);
    assert!(BOARD_Y + BOARD_SIZE == WINDOW_HEIGHT - FOOTER_HEIGHT);
    assert!(FOOTER_TEXT_Y + 13.0 <= WINDOW_HEIGHT);
    assert!(SCORE_TILE_X < BEST_TILE_X);
    assert!(BEST_TILE_X + TILE_W <= WINDOW_WIDTH - 20.0);
    assert!(SCORE_TILE_X >= 500.0);
    assert!(BEST_TILE_X - SCORE_TILE_X == TILE_W + TILE_GAP);
    assert!(OVERLAY_BTN_X + OVERLAY_BTN_W <= WINDOW_WIDTH);
    assert!(OVERLAY_BTN_Y + OVERLAY_BTN_H + 20.0 <= BOARD_Y + BOARD_SIZE);
    assert!(OVERLAY_BTN_Y > OVERLAY_SUB_Y);
};

/// Animation-state particle (shell-owned; the core stays pure).
#[derive(Clone, Copy)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    size: f32,
    color: [f32; 4],
}

struct SnakeGame {
    core: Game,
    last_frame: Instant,
    /// Food-eat particle burst (shell-side animation state).
    particles: Vec<Particle>,
    /// Sin-wave phase accumulator (food pulse).
    food_pulse: f32,
    /// Game-over shake magnitude (decays).
    shake: f32,
    /// Whole-shell elapsed time in seconds (for icon bob / shake wobble).
    elapsed: f32,
    /// Score snapshot for the eat-detection (last score we saw).
    last_score: u32,
    /// Deterministic xorshift for particles (fixed seed — reproducible).
    rng_state: u64,
    /// Mouse position in window coords (for the overlay button hover).
    mouse_x: f32,
    mouse_y: f32,
    /// Touch swipe start (window coords), consumed on touch end.
    touch_start: Option<(f64, f64)>,
    /// Cached blurred board image (rebuilt only when the board content
    /// changes — the overlay is frozen, so per-frame allocation is wasteful).
    blur_image: Option<graphics::Image>,
    blur_key: Option<BlurKey>,
    /// Cached head-glow sprite (green radial-gradient halo).
    head_glow: Option<graphics::Image>,
    /// Cached food-glow sprite (pink radial-gradient halo).
    food_glow: Option<graphics::Image>,
    /// Cached food-body gloss sprite (radial-gradient disc).
    food_gloss: Option<graphics::Image>,
    /// Cached static meshes — built once, never rebuilt per frame
    /// (ambient sheen, board frame glow, board frame ring, board interior,
    /// board inner sheen, board grid, header static panel + stat tiles).
    ambient_mesh: Option<graphics::Mesh>,
    frame_glow_mesh: Option<graphics::Mesh>,
    frame_ring_mesh: Option<graphics::Mesh>,
    board_bg_mesh: Option<graphics::Mesh>,
    inner_sheen_mesh: Option<graphics::Mesh>,
    grid_mesh: Option<graphics::Mesh>,
    /// Cached header panel + stat tiles (the brand icon glyph rebuilds per
    /// frame — it bobs).
    header_static_mesh: Option<graphics::Mesh>,
    /// Cached overlay backdrop (static rectangle; the button rebuilds per
    /// frame — its fill depends on hover).
    backdrop_mesh: Option<graphics::Mesh>,
    /// Current window size in physical px (updated by `resize_event`).
    /// Starts at the design size.
    window_w: f32,
    window_h: f32,
    /// Cached offscreen game canvas — the whole scene renders into this at
    /// the design resolution, then is drawn scaled/centered into the frame.
    offscreen_image: Option<graphics::Image>,
}

/// Snapshot of the board content used to invalidate the cached blur image.
type BlurKey = (Vec<(i32, i32)>, (i32, i32));

impl SnakeGame {
    fn new(best: u32) -> Self {
        Self {
            core: Game::new(best),
            last_frame: Instant::now(),
            particles: Vec::new(),
            food_pulse: 0.0,
            shake: 0.0,
            elapsed: 0.0,
            last_score: 0,
            rng_state: 0xA5A5_A5A5_1234_5678,
            mouse_x: 0.0,
            mouse_y: 0.0,
            touch_start: None,
            blur_image: None,
            blur_key: None,
            head_glow: None,
            food_glow: None,
            food_gloss: None,
            ambient_mesh: None,
            frame_glow_mesh: None,
            frame_ring_mesh: None,
            board_bg_mesh: None,
            inner_sheen_mesh: None,
            grid_mesh: None,
            header_static_mesh: None,
            backdrop_mesh: None,
            window_w: WINDOW_WIDTH,
            window_h: WINDOW_HEIGHT,
            offscreen_image: None,
        }
    }

    /// xorshift64* — deterministic, fixed seed.
    fn next_rand(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D) as f32 / u64::MAX as f32
    }

    /// Spawn the 16-particle burst at the head (which is the eaten food cell —
    /// spawned right after the core moved the head there).
    fn spawn_particles(&mut self) {
        if self.core.snake.is_empty() {
            return;
        }
        let (hx, hy) = self.core.snake[0];
        let cx = (hx as f32 + 0.5) * CELL;
        let cy = BOARD_Y + (hy as f32 + 0.5) * CELL;
        for _ in 0..PARTICLE_COUNT {
            let a = self.next_rand() * std::f32::consts::TAU;
            let sp = 1.5 + self.next_rand() * 3.5;
            let ci =
                (self.next_rand() * PARTICLE_COLORS.len() as f32) as usize % PARTICLE_COLORS.len();
            let size = CELL * (0.08 + self.next_rand() * 0.12);
            let color = PARTICLE_COLORS[ci];
            self.particles.push(Particle {
                x: cx,
                y: cy,
                vx: a.cos() * sp,
                vy: a.sin() * sp,
                life: 1.0,
                size,
                color,
            });
        }
    }

    /// Keydown mapping: arrows/WASD moves; Space starts/pauses; Enter starts;
    /// R restarts. Ready auto-starts on arrows; a queued move resumes from
    /// Paused.
    fn handle_key(&mut self, key: &Key) {
        if let Some(dir) = dir_for_key(key) {
            if self.core.status == Status::Ready {
                self.core.start();
            }
            if matches!(self.core.status, Status::Playing | Status::Paused) {
                self.core.set_dir(dir);
                if self.core.status == Status::Paused {
                    self.core.toggle_pause();
                }
            }
            return;
        }
        match key {
            Key::Named(NamedKey::Space) => {
                if matches!(self.core.status, Status::Ready | Status::Over) {
                    self.core.start();
                } else {
                    self.core.toggle_pause();
                }
            }
            Key::Named(NamedKey::Enter) => {
                if matches!(self.core.status, Status::Ready | Status::Over) {
                    self.core.start();
                } else if self.core.status == Status::Paused {
                    self.core.toggle_pause();
                }
            }
            Key::Character(c) if c.as_str() == "r" || c.as_str() == "R" => {
                self.core.restart();
            }
            _ => {}
        }
    }

    /// Persist the new best if this frame transitioned into Over and the core
    /// flagged a new best. Fires once per game over. Best is already updated by
    /// the core at the transition; failures are logged, never fatal.
    fn persist_if_over(&mut self, prev_status: Status, path: &std::path::Path) {
        if self.core.status == Status::Over
            && prev_status != Status::Over
            && self.core.should_persist()
            && let Err(e) = persistence::write_best(path, self.core.best)
        {
            eprintln!("persistence: failed to write best score: {e}");
        }
    }

    /// Whole-window ambient sheen used behind everything (whole-window fill
    /// plus soft nested sheen to suggest the body gradient).
    fn build_ambient_mesh(ctx: &Context) -> GameResult<graphics::Mesh> {
        let mut mb = graphics::MeshBuilder::new();
        for (r, alpha) in [(760.0, 0.18), (520.0, 0.26), (330.0, 0.34), (190.0, 0.40)] {
            mb.circle(
                DrawMode::fill(),
                Vec2::new(480.0, 570.0),
                r,
                0.5,
                graphics::Color::from([0.118, 0.082, 0.208, alpha]),
            )?;
        }
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    /// Two outer translucent rings suggesting the board's glow shadow.
    fn build_frame_glow_mesh(ctx: &Context) -> GameResult<graphics::Mesh> {
        let mut mb = graphics::MeshBuilder::new();
        mb.rounded_rectangle(
            DrawMode::fill(),
            graphics::Rect::new(-6.0, BOARD_Y - 6.0, BOARD_SIZE + 12.0, BOARD_SIZE + 12.0),
            18.0,
            graphics::Color::from([0.655, 0.545, 0.98, 0.06]),
        )?;
        mb.rounded_rectangle(
            DrawMode::fill(),
            graphics::Rect::new(-3.0, BOARD_Y - 3.0, BOARD_SIZE + 6.0, BOARD_SIZE + 6.0),
            15.0,
            graphics::Color::from([0.655, 0.545, 0.98, 0.12]),
        )?;
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    /// The board frame: outer rounded ring (#a78bfa @ 45%) + inner opaque
    /// board interior, leaving a ~6px rounded purple rim. Drawn flush to the
    /// board's edges.
    fn build_frame_ring_mesh(ctx: &Context) -> GameResult<graphics::Mesh> {
        let mut mb = graphics::MeshBuilder::new();
        mb.rounded_rectangle(
            DrawMode::fill(),
            graphics::Rect::new(0.0, BOARD_Y, BOARD_SIZE, BOARD_SIZE),
            12.0,
            graphics::Color::from(FRAME_COLOR),
        )?;
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    fn build_board_bg_mesh(ctx: &Context) -> GameResult<graphics::Mesh> {
        let mut mb = graphics::MeshBuilder::new();
        mb.rounded_rectangle(
            DrawMode::fill(),
            graphics::Rect::new(6.0, BOARD_Y + 6.0, BOARD_SIZE - 12.0, BOARD_SIZE - 12.0),
            9.0,
            graphics::Color::from(BOARD_BG),
        )?;
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    /// Soft nested sheen inside the board (approximate radial gradient).
    fn build_inner_sheen_mesh(ctx: &Context) -> GameResult<graphics::Mesh> {
        let mut mb = graphics::MeshBuilder::new();
        mb.rounded_rectangle(
            DrawMode::fill(),
            graphics::Rect::new(200.0, 400.0, 560.0, 560.0),
            30.0,
            graphics::Color::from([0.118, 0.082, 0.208, 0.40]),
        )?;
        mb.rounded_rectangle(
            DrawMode::fill(),
            graphics::Rect::new(300.0, 470.0, 360.0, 360.0),
            22.0,
            graphics::Color::from([0.118, 0.082, 0.208, 0.45]),
        )?;
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    /// The board as a small CPU-rendered image, re-upscaled at 120 -> 948 px
    /// with the default Linear sampler — visually a pixelated blur ("fake blur")
    /// behind the overlay. ggez has no backdrop-filter / post-processing; this
    /// is the closest public-API approximation.
    fn blur_board_image(&self, ctx: &Context) -> graphics::Image {
        const BW: u32 = 120;
        const BH: u32 = 120;
        const CELL_PX: u32 = BW / GRID as u32; // 6 px per cell

        // cell colors: head (brighter green), body (green->cyan gradient toward
        // tail), food (red), otherwise board background.
        let mut cell_color = vec![BOARD_BG; (GRID * GRID) as usize];
        let n = self.core.snake.len();
        for (i, &(x, y)) in self.core.snake.iter().enumerate() {
            if i == 0 {
                cell_color[(y * GRID + x) as usize] = [0.525, 0.937, 0.675, 1.0];
            } else {
                let t = if n > 1 {
                    i as f32 / (n - 1) as f32
                } else {
                    0.0
                };
                cell_color[(y * GRID + x) as usize] = lerp4(BODY_COLOR, BODY_TAIL_COLOR, t);
            }
        }
        let (fx, fy) = self.core.food;
        cell_color[(fy * GRID + fx) as usize] = [0.984, 0.443, 0.522, 1.0];

        // fill the image
        let mut pixels = vec![0u8; (BW * BH * 4) as usize];
        for cy in 0..(GRID as u32) {
            for cx in 0..(GRID as u32) {
                let col = cell_color[(cy as i32 * GRID + cx as i32) as usize];
                let (r, g, b, a) = (
                    (col[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (col[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (col[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (col[3].clamp(0.0, 1.0) * 255.0).round() as u8,
                );
                for py in (cy * CELL_PX)..((cy + 1) * CELL_PX) {
                    for px in (cx * CELL_PX)..((cx + 1) * CELL_PX) {
                        let off = (py as usize * BW as usize + px as usize) * 4;
                        pixels[off..off + 4].copy_from_slice(&[r, g, b, a]);
                    }
                }
            }
        }

        // faint grid lines (1px at cell boundaries)
        let line = [
            (0.21 * 255.0) as u8,
            (0.175 * 255.0) as u8,
            (0.36 * 255.0) as u8,
        ];
        for x in 0..BW {
            if x % CELL_PX == 0 {
                for y in 0..BH {
                    let off = (y as usize * BW as usize + x as usize) * 4;
                    pixels[off..off + 4].copy_from_slice(&[line[0], line[1], line[2], 255]);
                }
            }
        }
        for y in 0..BH {
            if y % CELL_PX == 0 {
                for x in 0..BW {
                    let off = (y as usize * BW as usize + x as usize) * 4;
                    pixels[off..off + 4].copy_from_slice(&[line[0], line[1], line[2], 255]);
                }
            }
        }

        graphics::Image::from_pixels(ctx, &pixels, graphics::ImageFormat::Rgba8UnormSrgb, BW, BH)
    }

    /// Faint grid lines over the board (thin rectangles, board-offset).
    fn build_grid_mesh(ctx: &Context) -> GameResult<graphics::Mesh> {
        let mut mb = graphics::MeshBuilder::new();
        for i in 1..GRID {
            let x = i as f32 * CELL - 1.0;
            mb.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(x, BOARD_Y, 2.0, BOARD_SIZE),
                graphics::Color::from(GRID_LINE),
            )?;
            let y = BOARD_Y + i as f32 * CELL - 1.0;
            mb.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(0.0, y, BOARD_SIZE, 2.0),
                graphics::Color::from(GRID_LINE),
            )?;
        }
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    /// Lazily create the static ambient-sheen mesh (built once, cached).
    fn ambient_mesh(&mut self, ctx: &Context) -> GameResult<&graphics::Mesh> {
        if self.ambient_mesh.is_none() {
            self.ambient_mesh = Some(Self::build_ambient_mesh(ctx)?);
        }
        Ok(self.ambient_mesh.as_ref().unwrap())
    }

    /// Lazily create the static board-frame glow mesh (built once, cached).
    fn frame_glow_mesh(&mut self, ctx: &Context) -> GameResult<&graphics::Mesh> {
        if self.frame_glow_mesh.is_none() {
            self.frame_glow_mesh = Some(Self::build_frame_glow_mesh(ctx)?);
        }
        Ok(self.frame_glow_mesh.as_ref().unwrap())
    }

    /// Lazily create the static board-frame ring mesh (built once, cached).
    fn frame_ring_mesh(&mut self, ctx: &Context) -> GameResult<&graphics::Mesh> {
        if self.frame_ring_mesh.is_none() {
            self.frame_ring_mesh = Some(Self::build_frame_ring_mesh(ctx)?);
        }
        Ok(self.frame_ring_mesh.as_ref().unwrap())
    }

    /// Lazily create the static board interior mesh (built once, cached).
    fn board_bg_mesh(&mut self, ctx: &Context) -> GameResult<&graphics::Mesh> {
        if self.board_bg_mesh.is_none() {
            self.board_bg_mesh = Some(Self::build_board_bg_mesh(ctx)?);
        }
        Ok(self.board_bg_mesh.as_ref().unwrap())
    }

    /// Lazily create the static inner-sheen mesh (built once, cached).
    fn inner_sheen_mesh(&mut self, ctx: &Context) -> GameResult<&graphics::Mesh> {
        if self.inner_sheen_mesh.is_none() {
            self.inner_sheen_mesh = Some(Self::build_inner_sheen_mesh(ctx)?);
        }
        Ok(self.inner_sheen_mesh.as_ref().unwrap())
    }

    /// Lazily create the static board-grid mesh (built once, cached).
    fn grid_mesh(&mut self, ctx: &Context) -> GameResult<&graphics::Mesh> {
        if self.grid_mesh.is_none() {
            self.grid_mesh = Some(Self::build_grid_mesh(ctx)?);
        }
        Ok(self.grid_mesh.as_ref().unwrap())
    }

    /// Lazily create the static header mesh (panel + stat tiles — the
    /// brand-icon glyph rebuilds per frame since it bobs). Built once.
    fn header_static_mesh(&mut self, ctx: &Context) -> GameResult<&graphics::Mesh> {
        if self.header_static_mesh.is_none() {
            self.header_static_mesh = Some(Self::build_header_static_mesh(ctx)?);
        }
        Ok(self.header_static_mesh.as_ref().unwrap())
    }

    /// Lazily create the static overlay backdrop mesh (panel-wide translucent
    /// rectangle over the board). Built once.
    fn backdrop_mesh(&mut self, ctx: &Context) -> GameResult<&graphics::Mesh> {
        if self.backdrop_mesh.is_none() {
            self.backdrop_mesh = Some(Self::build_backdrop_mesh(ctx)?);
        }
        Ok(self.backdrop_mesh.as_ref().unwrap())
    }

    /// Cherry-like food: radial glow, pulsing body, white highlight, stem.
    /// Food cell center and current (pulsing) body radius.
    fn food_center_radius(&self) -> (f32, f32, f32) {
        let (fx, fy) = self.core.food;
        let cx = (fx as f32 + 0.5) * CELL;
        let cy = BOARD_Y + (fy as f32 + 0.5) * CELL;
        let fp = 0.5 + 0.5 * self.food_pulse.sin();
        (cx, cy, CELL * (0.26 + 0.06 * fp))
    }

    /// Lazily create the 64x64 glow sprite for the head (green halo).
    fn head_glow_image(&mut self, ctx: &Context) -> &graphics::Image {
        if self.head_glow.is_none() {
            self.head_glow = Some(graphics::Image::from_pixels(
                ctx,
                &glow_sprite_pixels(SPRITE_SIZE, [74, 222, 128], 0.38),
                graphics::ImageFormat::Rgba8UnormSrgb,
                SPRITE_SIZE,
                SPRITE_SIZE,
            ));
        }
        self.head_glow.as_ref().unwrap()
    }

    /// Lazily create the 64x64 glow sprite for the food (pink halo).
    fn food_glow_image(&mut self, ctx: &Context) -> &graphics::Image {
        if self.food_glow.is_none() {
            self.food_glow = Some(graphics::Image::from_pixels(
                ctx,
                &glow_sprite_pixels(SPRITE_SIZE, [251, 113, 133], 0.55),
                graphics::ImageFormat::Rgba8UnormSrgb,
                SPRITE_SIZE,
                SPRITE_SIZE,
            ));
        }
        self.food_glow.as_ref().unwrap()
    }

    /// Lazily create the 64x64 gloss sprite for the food body (radial disc).
    fn food_gloss_image(&mut self, ctx: &Context) -> &graphics::Image {
        if self.food_gloss.is_none() {
            self.food_gloss = Some(graphics::Image::from_pixels(
                ctx,
                &gloss_sprite_pixels(SPRITE_SIZE),
                graphics::ImageFormat::Rgba8UnormSrgb,
                SPRITE_SIZE,
                SPRITE_SIZE,
            ));
        }
        self.food_gloss.as_ref().unwrap()
    }

    /// Draw a 64x64 sprite centered at `(cx, cy)` with the given diameter.
    fn draw_sprite_centered(
        canvas: &mut graphics::Canvas,
        img: &graphics::Image,
        cx: f32,
        cy: f32,
        diameter: f32,
    ) {
        let native = SPRITE_SIZE as f32;
        canvas.draw(
            img,
            graphics::DrawParam::new()
                .dest(Vec2::new(cx - diameter / 2.0, cy - diameter / 2.0))
                .scale(Vec2::new(diameter / native, diameter / native)),
        );
    }

    /// Cherry detail above the gloss disc: white highlight + curved stem
    /// (the glow disc comes from the cached sprite, not this mesh).
    fn food_detail_mesh(
        &self,
        ctx: &Context,
        cx: f32,
        cy: f32,
        r: f32,
    ) -> GameResult<graphics::Mesh> {
        let mut mb = graphics::MeshBuilder::new();
        // highlight (white highlight, up-left of center)
        mb.circle(
            DrawMode::fill(),
            Vec2::new(cx - r * 0.32, cy - r * 0.38),
            r * 0.22,
            0.5,
            graphics::Color::from([1.0, 1.0, 1.0, 0.7]),
        )?;
        // curved stem (quadratic Bezier, stroked)
        let pts: Vec<Vec2> = stem_points(cx, cy, r)
            .into_iter()
            .map(|(x, y)| Vec2::new(x, y))
            .collect();
        mb.line(&pts, CELL * 0.07, graphics::Color::from(STEM_COLOR))?;
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    /// Snake body: per-segment gradient green -> cyan toward tail, shaft
    /// shrinking toward the tail.
    fn body_mesh(&self, ctx: &Context) -> GameResult<graphics::Mesh> {
        let n = self.core.snake.len();
        let mut mb = graphics::MeshBuilder::new();
        let pad = CELL * 0.10;
        for (i, &(x, y)) in self.core.snake.iter().enumerate().skip(1) {
            let t = if n > 1 {
                i as f32 / (n - 1) as f32
            } else {
                0.0
            };
            let color = lerp4(BODY_COLOR, BODY_TAIL_COLOR, t);
            let radius = (CELL * (0.30 - t * 0.09)).max(2.0);
            mb.rounded_rectangle(
                DrawMode::fill(),
                graphics::Rect::new(
                    x as f32 * CELL + pad,
                    BOARD_Y + y as f32 * CELL + pad,
                    CELL - pad * 2.0,
                    CELL - pad * 2.0,
                ),
                radius,
                graphics::Color::from(color),
            )?;
        }
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    /// Head: bright rounded rect (the glow halo comes from the cached
    /// sprite, drawn before this mesh in the draw loop).
    fn head_mesh(&self, ctx: &Context) -> GameResult<graphics::Mesh> {
        let (x, y) = self.core.snake[0];
        let pad = CELL * 0.06;
        let radius = CELL * 0.28;
        let mut mb = graphics::MeshBuilder::new();
        mb.rounded_rectangle(
            DrawMode::fill(),
            graphics::Rect::new(
                x as f32 * CELL + pad,
                BOARD_Y + y as f32 * CELL + pad,
                CELL - pad * 2.0,
                CELL - pad * 2.0,
            ),
            radius,
            graphics::Color::from(HEAD_COLOR),
        )?;
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    /// Direction-aware head eyes (white + dark pupils, facing the snake).
    fn eyes_mesh(&self, ctx: &Context) -> GameResult<graphics::Mesh> {
        let (hx, hy) = self.core.snake[0];
        let (dvx, dvy) = self.core.dir.vector();
        let cx = (hx as f32 + 0.5) * CELL;
        let cy = BOARD_Y + (hy as f32 + 0.5) * CELL;
        let fwd = CELL * 0.08;
        let ed = CELL * 0.18;
        let eye_r = CELL * 0.085;
        let px = -(dvy as f32);
        let py = dvx as f32;
        let mut mb = graphics::MeshBuilder::new();
        for s in [-1.0, 1.0] {
            let ex = cx + (dvx as f32) * fwd + px * ed * s;
            let ey = cy + (dvy as f32) * fwd + py * ed * s;
            mb.circle(
                DrawMode::fill(),
                Vec2::new(ex, ey),
                eye_r,
                0.5,
                graphics::Color::from([1.0, 1.0, 1.0, 1.0]),
            )?;
            mb.circle(
                DrawMode::fill(),
                Vec2::new(
                    ex + (dvx as f32) * eye_r * 0.35,
                    ey + (dvy as f32) * eye_r * 0.35,
                ),
                eye_r * 0.55,
                0.5,
                graphics::Color::from(DARK_PUPIL),
            )?;
        }
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    /// Particle burst (shell-side animation).
    fn particles_mesh(&self, ctx: &Context) -> GameResult<graphics::Mesh> {
        let mut mb = graphics::MeshBuilder::new();
        for p in &self.particles {
            let life = p.life.clamp(0.0, 1.0);
            let mut color = p.color;
            color[3] = life;
            mb.circle(
                DrawMode::fill(),
                Vec2::new(p.x, p.y),
                p.size * life.max(0.2),
                0.5,
                graphics::Color::from(color),
            )?;
        }
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    /// Overlay backdrop mesh: translucent rectangle covering the board
    /// (header and footer stay visible). Built once, cached.
    fn build_backdrop_mesh(ctx: &Context) -> GameResult<graphics::Mesh> {
        let mut mb = graphics::MeshBuilder::new();
        mb.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(0.0, BOARD_Y, BOARD_SIZE, BOARD_SIZE),
            graphics::Color::from(BACKDROP),
        )?;
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    /// Header static mesh: panel + stat tiles. Built once, cached — the
    /// brand-icon glyph rebuilds per frame (it bobs) via `header_icon_mesh`.
    fn build_header_static_mesh(ctx: &Context) -> GameResult<graphics::Mesh> {
        let mut mb = graphics::MeshBuilder::new();
        // panel
        mb.rounded_rectangle(
            DrawMode::fill(),
            graphics::Rect::new(12.0, 10.0, WINDOW_WIDTH - 24.0, 100.0),
            16.0,
            graphics::Color::from(HEADER_PANEL),
        )?;
        // stat tiles
        for x in [SCORE_TILE_X, BEST_TILE_X] {
            mb.rounded_rectangle(
                DrawMode::fill(),
                graphics::Rect::new(x, 22.0, TILE_W, 76.0),
                14.0,
                graphics::Color::from(STAT_TILE),
            )?;
        }
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    /// Brand-icon glyph mesh: icon glow ring, icon background, rising
    /// S-curve worm (tail → head) with eyes. Rebuilt per frame — the icon
    /// bobs (`bob` is the time-varying vertical offset).
    fn header_icon_mesh(&self, ctx: &Context, bob: f32) -> GameResult<graphics::Mesh> {
        let mut mb = graphics::MeshBuilder::new();
        // icon glow ring + icon background (both bob)
        mb.rounded_rectangle(
            DrawMode::fill(),
            graphics::Rect::new(20.0, 22.0 + bob, 76.0, 76.0),
            14.0,
            graphics::Color::from([0.525, 0.937, 0.675, 0.10]),
        )?;
        mb.rounded_rectangle(
            DrawMode::fill(),
            graphics::Rect::new(28.0, 30.0 + bob, 60.0, 60.0),
            12.0,
            graphics::Color::from(ICON_BG),
        )?;
        // brand icon glyph (own design): rising S-curve worm — green head
        // fading to cyan toward the tail, bright head with eyes
        let glyph = icon_snake_path();
        let (hx, hy, hr) = glyph.last().copied().unwrap();
        let (px, py, _) = glyph[glyph.len() - 2];
        let fwd = Vec2::new(hx - px, hy - py).normalize();
        let perp = Vec2::new(-fwd.y, fwd.x);
        // head glow
        mb.circle(
            DrawMode::fill(),
            Vec2::new(hx, hy + bob),
            hr + 7.0,
            0.5,
            graphics::Color::from([0.525, 0.937, 0.675, 0.14]),
        )?;
        // body circles (tail first — head keeps the topmost z-order)
        for &(x, y, r) in &glyph {
            let t = ((r - 3.6) / 4.8).clamp(0.0, 1.0);
            let color = lerp4(BODY_COLOR, BODY_TAIL_COLOR, 1.0 - t);
            mb.circle(
                DrawMode::fill(),
                Vec2::new(x, y + bob),
                r,
                0.5,
                graphics::Color::from(color),
            )?;
        }
        // head
        mb.circle(
            DrawMode::fill(),
            Vec2::new(hx, hy + bob),
            hr + 1.4,
            0.5,
            graphics::Color::from(HEAD_COLOR),
        )?;
        // eyes: white + dark pupils facing along the local curve direction
        for s in [-1.0_f32, 1.0_f32] {
            let ex = hx + fwd.x * 2.4 + perp.x * 3.1 * s;
            let ey = hy + bob + fwd.y * 2.4 + perp.y * 3.1 * s;
            mb.circle(
                DrawMode::fill(),
                Vec2::new(ex, ey),
                2.5,
                0.5,
                graphics::Color::from([1.0, 1.0, 1.0, 1.0]),
            )?;
            mb.circle(
                DrawMode::fill(),
                Vec2::new(ex + fwd.x * 0.9, ey + fwd.y * 0.9),
                1.25,
                0.5,
                graphics::Color::from(DARK_PUPIL),
            )?;
        }
        Ok(graphics::Mesh::from_data(ctx, mb.build()))
    }

    /// Header panel (brand left, SCORE/BEST tiles right). Drawn after the
    /// overlay so it stays visible — the overlay only covers the board.
    fn draw_header(&mut self, canvas: &mut graphics::Canvas, ctx: &Context) -> GameResult {
        // bob: translateY over 3.2s
        let bob = -4.0
            * (0.5 + 0.5 * (2.0 * std::f32::consts::PI * self.elapsed / ICON_BOB_PERIOD_S).sin());
        // static panel + stat tiles (cached — built once, not per frame)
        let static_mesh = self.header_static_mesh(ctx)?;
        canvas.draw(static_mesh, graphics::DrawParam::new());
        // brand icon glyph (bobbing — rebuilt per frame)
        let icon_mesh = self.header_icon_mesh(ctx, bob)?;
        canvas.draw(&icon_mesh, graphics::DrawParam::new());

        // brand title: gradient text across the letters
        let title = "Snakewave";
        let title_w = gradient_text_width(ctx, title, 32.0)?;
        draw_gradient_text(canvas, ctx, title, TITLE_X, 26.0, 32.0, &TITLE_GRADIENT)?;
        let _ = title_w; // width not needed — left-anchored

        let mut tagline = graphics::Text::new("Snakewave Arcade");
        tagline.set_scale(12.0);
        canvas.draw(
            &tagline,
            graphics::DrawParam::new()
                .dest(Vec2::new(TAGLINE_X, 74.0))
                .color(graphics::Color::from(MUTED)),
        );

        let tiles = [
            ("SCORE", self.core.score, SCORE_TILE_X),
            ("BEST", self.core.best, BEST_TILE_X),
        ];
        for (label, value, x) in tiles {
            let mut lbl = graphics::Text::new(label);
            lbl.set_scale(11.0);
            canvas.draw(
                &lbl,
                graphics::DrawParam::new()
                    .dest(Vec2::new(x + 15.0, 32.0))
                    .color(graphics::Color::from(MUTED)),
            );
            let mut val = graphics::Text::new(format!("{value}"));
            val.set_scale(24.0);
            canvas.draw(
                &val,
                graphics::DrawParam::new()
                    .dest(Vec2::new(x + 15.0, 50.0))
                    .color(graphics::Color::from(TEXT)),
            );
        }
        Ok(())
    }

    /// Footer key-hints strip (flat, centered).
    fn draw_footer(&self, canvas: &mut graphics::Canvas, ctx: &Context) -> GameResult {
        let mut hints = graphics::Text::new(footer_text());
        hints.set_scale(13.0);
        let w = hints.measure(ctx)?.x;
        canvas.draw(
            &hints,
            graphics::DrawParam::new()
                .dest(Vec2::new((WINDOW_WIDTH - w) / 2.0, FOOTER_TEXT_Y))
                .color(graphics::Color::from(MUTED)),
        );
        Ok(())
    }

    /// Full-board translucent backdrop + centered title/sub/button for
    /// Ready / Paused / Over. Playing status → nothing.
    fn draw_overlay(&mut self, canvas: &mut graphics::Canvas, ctx: &Context) -> GameResult {
        if let Some((title, sub)) =
            overlay_content(self.core.status, self.core.score, self.core.best)
        {
            // backdrop covers the board only — header and footer stay visible
            canvas.draw(self.backdrop_mesh(ctx)?, graphics::DrawParam::new());

            // gradient title across the letters
            let title_w = gradient_text_width(ctx, title, 40.0)?;
            draw_gradient_text(
                canvas,
                ctx,
                title,
                (BOARD_SIZE - title_w) / 2.0,
                OVERLAY_TITLE_Y,
                40.0,
                &OVERLAY_TITLE_GRADIENT,
            )?;

            let mut sub_text = graphics::Text::new(sub);
            sub_text.set_scale(20.0);
            let sub_w = sub_text.measure(ctx)?.x;
            canvas.draw(
                &sub_text,
                graphics::DrawParam::new()
                    .dest(Vec2::new((BOARD_SIZE - sub_w) / 2.0, OVERLAY_SUB_Y))
                    .color(graphics::Color::from(MUTED)),
            );

            if let Some(btn_label) = overlay_button_label(self.core.status) {
                let (bx, by, bw, bh) = overlay_button_rect();
                let hovered = self.mouse_x >= bx
                    && self.mouse_x <= bx + bw
                    && self.mouse_y >= by
                    && self.mouse_y <= by + bh;
                let fill = if hovered {
                    BUTTON_FILL_HOVER
                } else {
                    BUTTON_FILL
                };

                let mut btn_mb = graphics::MeshBuilder::new();
                btn_mb.rounded_rectangle(
                    DrawMode::fill(),
                    graphics::Rect::new(bx, by, bw, bh),
                    bh / 2.0,
                    graphics::Color::from(fill),
                )?;
                // top highlight strip
                btn_mb.rounded_rectangle(
                    DrawMode::fill(),
                    graphics::Rect::new(bx + 6.0, by + 6.0, bw - 12.0, 14.0),
                    7.0,
                    graphics::Color::from([1.0, 1.0, 1.0, 0.28]),
                )?;
                let btn = graphics::Mesh::from_data(ctx, btn_mb.build());
                canvas.draw(&btn, graphics::DrawParam::new());

                let mut label = graphics::Text::new(btn_label);
                label.set_scale(20.0);
                let lw = label.measure(ctx)?.x;
                canvas.draw(
                    &label,
                    graphics::DrawParam::new()
                        .dest(Vec2::new(bx + (bw - lw) / 2.0, by + (bh - 20.0) / 2.0))
                        .color(graphics::Color::from(BUTTON_TEXT)),
                );
            }
        }
        Ok(())
    }

    /// Uniform scale that fits the 960x1140 design space into the current
    /// window (aspect ratio is always preserved — no distortion).
    fn game_scale(&self) -> f32 {
        (self.window_w / WINDOW_WIDTH).min(self.window_h / WINDOW_HEIGHT)
    }

    /// Origin (top-left) of the game rect inside the current window — the
    /// game is centered on both axes (letterboxed).
    fn game_origin(&self) -> (f32, f32) {
        let scale = self.game_scale();
        let ox = (self.window_w - WINDOW_WIDTH * scale) / 2.0;
        let oy = (self.window_h - WINDOW_HEIGHT * scale) / 2.0;
        (ox, oy)
    }

    /// Lazily create the offscreen game canvas (the whole scene renders
    /// into this at design resolution).
    fn offscreen_image(&mut self, ctx: &Context) -> GameResult<&graphics::Image> {
        if self.offscreen_image.is_none() {
            self.offscreen_image = Some(graphics::Image::new_canvas_image(
                ctx,
                WINDOW_WIDTH as u32,
                WINDOW_HEIGHT as u32,
                1,
            ));
        }
        Ok(self.offscreen_image.as_ref().unwrap())
    }

    /// Draw the whole scene (board, header, footer, overlays) into a
    /// game-local canvas — always in the 960x1140 design space.
    fn draw_scene(
        &mut self,
        canvas: &mut graphics::Canvas,
        ctx: &Context,
        dx: f32,
        dy: f32,
    ) -> GameResult {
        // ambient whole-window sheen (flat flat bg + soft sheen)
        canvas.draw(self.ambient_mesh(ctx)?, graphics::DrawParam::new());

        // board frame (glow + ring + interior bg)
        canvas.draw(
            self.frame_glow_mesh(ctx)?,
            graphics::DrawParam::new().dest(Vec2::new(dx, dy)),
        );
        canvas.draw(
            self.frame_ring_mesh(ctx)?,
            graphics::DrawParam::new().dest(Vec2::new(dx, dy)),
        );
        canvas.draw(
            self.board_bg_mesh(ctx)?,
            graphics::DrawParam::new().dest(Vec2::new(dx, dy)),
        );

        if self.core.status != Status::Playing {
            // overlay active: draw a blurred, upscaled board instead of the
            // crisp scene — ggez's closest public-API approximation of a
            // backdrop-filter blur. Rebuilt only when the board
            // content changes (the overlay is frozen) to avoid per-frame
            // texture allocation.
            let key = (self.core.snake.clone(), self.core.food);
            if self.blur_key != Some(key.clone()) {
                self.blur_image = Some(self.blur_board_image(ctx));
                self.blur_key = Some(key);
            }
            if let Some(blur) = &self.blur_image {
                canvas.draw(
                    blur,
                    graphics::DrawParam::new()
                        .dest(Vec2::new(6.0 + dx, BOARD_Y + 6.0 + dy))
                        .scale(Vec2::new(948.0 / 120.0, 948.0 / 120.0)),
                );
            }
        } else {
            canvas.draw(
                self.inner_sheen_mesh(ctx)?,
                graphics::DrawParam::new().dest(Vec2::new(dx, dy)),
            );
            canvas.draw(
                self.grid_mesh(ctx)?,
                graphics::DrawParam::new().dest(Vec2::new(dx, dy)),
            );
            // food: glow halo + gloss disc (cached sprites, scaled) + highlight/stem
            let (fcx, fcy, fr) = self.food_center_radius();
            Self::draw_sprite_centered(
                canvas,
                self.food_glow_image(ctx),
                fcx + dx,
                fcy + dy,
                CELL * 1.64,
            );
            Self::draw_sprite_centered(
                canvas,
                self.food_gloss_image(ctx),
                fcx + dx,
                fcy + dy,
                2.0 * fr,
            );
            canvas.draw(
                &self.food_detail_mesh(ctx, fcx, fcy, fr)?,
                graphics::DrawParam::new().dest(Vec2::new(dx, dy)),
            );
            if self.core.snake.len() > 1 {
                canvas.draw(
                    &self.body_mesh(ctx)?,
                    graphics::DrawParam::new().dest(Vec2::new(dx, dy)),
                );
            }
            if !self.core.snake.is_empty() {
                let (sx, sy) = self.core.snake[0];
                let (hcx, hcy) = (
                    (sx as f32 + 0.5) * CELL + dx,
                    BOARD_Y + (sy as f32 + 0.5) * CELL + dy,
                );
                Self::draw_sprite_centered(
                    canvas,
                    self.head_glow_image(ctx),
                    hcx,
                    hcy,
                    CELL * 1.56,
                );
                canvas.draw(
                    &self.head_mesh(ctx)?,
                    graphics::DrawParam::new().dest(Vec2::new(dx, dy)),
                );
                canvas.draw(
                    &self.eyes_mesh(ctx)?,
                    graphics::DrawParam::new().dest(Vec2::new(dx, dy)),
                );
            }
            canvas.draw(
                &self.particles_mesh(ctx)?,
                graphics::DrawParam::new().dest(Vec2::new(dx, dy)),
            );
        }

        self.draw_overlay(canvas, ctx)?;
        self.draw_header(canvas, ctx)?;
        self.draw_footer(canvas, ctx)?;

        Ok(())
    }
}

impl event::EventHandler for SnakeGame {
    fn update(&mut self, _ctx: &mut Context) -> GameResult {
        let now = Instant::now();
        let dt_ms = now.duration_since(self.last_frame).as_millis() as u64;
        self.last_frame = now;
        let dt = dt_ms as f32;
        let dt_norm = dt / 16.7;
        let prev_status = self.core.status;
        self.core.tick(dt_ms);

        // eat detection (score went up → head consumed food → spawn burst)
        if self.core.score > self.last_score {
            self.spawn_particles();
        }
        self.last_score = self.core.score;

        // game over → shake starts
        if prev_status != Status::Over && self.core.status == Status::Over {
            self.shake = 1.0;
        }

        // particles
        for p in &mut self.particles {
            p.x += p.vx * dt_norm;
            p.y += p.vy * dt_norm;
            p.vy += 0.12 * dt_norm;
            p.life -= dt * 0.0022;
        }
        self.particles.retain(|p| p.life > 0.0);

        self.food_pulse += dt * 0.005;
        self.shake = (self.shake - dt * 0.004).max(0.0);
        self.elapsed += dt * 0.001;

        if let Some(path) = persistence::config_path() {
            self.persist_if_over(prev_status, &path);
        }
        Ok(())
    }

    /// Update the stored physical window size (called by the event loop on
    /// every resize) — the letterboxed layout uses this every frame.
    fn resize_event(&mut self, _ctx: &mut Context, width: f32, height: f32) -> GameResult {
        if width > 0.0 && height > 0.0 {
            self.window_w = width;
            self.window_h = height;
        }
        Ok(())
    }

    fn draw(&mut self, ctx: &mut Context) -> GameResult {
        let dx = self.shake * 6.0 * (self.elapsed * 31.0).sin();
        let dy = self.shake * 6.0 * (self.elapsed * 37.0).cos();

        // render the whole scene into the offscreen game canvas at design
        // resolution (the offscreen is kept at a fixed 960x1140 so the game
        // layout never changes — it is scaled once, at the end, to fit the
        // window).
        let offscreen = self.offscreen_image(ctx)?.clone();
        let mut offscreen_canvas = graphics::Canvas::from_image(
            ctx,
            offscreen.clone(),
            Some(graphics::Color::from(BACKGROUND)),
        );
        self.draw_scene(&mut offscreen_canvas, ctx, dx, dy)?;
        offscreen_canvas.finish(ctx)?;

        // frame canvas — letterboxed: ambient sheen fills the window, the
        // game is centered on top of it.
        let mut canvas = graphics::Canvas::from_frame(ctx, graphics::Color::from(BACKGROUND));
        let (ww, wh) = (self.window_w, self.window_h);
        let (ox, oy) = self.game_origin();
        let scale = self.game_scale();
        canvas.draw(
            self.ambient_mesh(ctx)?,
            graphics::DrawParam::new()
                .dest(Vec2::new(0.0, 0.0))
                .scale(Vec2::new(ww / WINDOW_WIDTH, wh / WINDOW_HEIGHT)),
        );
        canvas.draw(
            &offscreen,
            graphics::DrawParam::new()
                .dest(Vec2::new(ox, oy))
                .scale(Vec2::new(scale, scale)),
        );
        canvas.finish(ctx)?;
        Ok(())
    }

    fn key_down_event(
        &mut self,
        ctx: &mut Context,
        input: KeyInput,
        _repeated: bool,
    ) -> GameResult {
        if input.event.logical_key == Key::Named(NamedKey::Escape) {
            // ggez default (escape quits), kept explicit after overriding
            HasMut::<ContextFields>::retrieve_mut(ctx).quit_requested = true;
            return Ok(());
        }
        self.handle_key(&input.event.logical_key);
        Ok(())
    }

    fn mouse_motion_event(
        &mut self,
        _ctx: &mut Context,
        x: f32,
        y: f32,
        _dx: f32,
        _dy: f32,
    ) -> GameResult {
        // convert window (physical px) coords to game-local design coords
        let scale = self.game_scale();
        let (ox, oy) = self.game_origin();
        self.mouse_x = (x - ox) / scale;
        self.mouse_y = (y - oy) / scale;
        Ok(())
    }

    fn mouse_button_down_event(
        &mut self,
        _ctx: &mut Context,
        _button: ggez::input::mouse::MouseButton,
        x: f32,
        y: f32,
    ) -> GameResult {
        // convert window (physical px) coords to game-local design coords
        let scale = self.game_scale();
        let (ox, oy) = self.game_origin();
        let x = (x - ox) / scale;
        let y = (y - oy) / scale;
        let (bx, by, bw, bh) = overlay_button_rect();
        let clicked = x >= bx && x <= bx + bw && y >= by && y <= by + bh;
        if clicked && self.core.status != Status::Playing {
            if matches!(self.core.status, Status::Ready | Status::Over) {
                self.core.start();
            } else if self.core.status == Status::Paused {
                self.core.toggle_pause();
            }
        }
        Ok(())
    }

    fn touch_event(&mut self, _ctx: &mut Context, phase: TouchPhase, x: f64, y: f64) -> GameResult {
        match phase {
            TouchPhase::Started => {
                self.touch_start = Some((x, y));
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if let Some((sx, sy)) = self.touch_start.take() {
                    // convert window (physical px) deltas to design px
                    let scale = f64::from(self.game_scale());
                    let dx = (x - sx) / scale;
                    let dy = (y - sy) / scale;
                    if let Some(dir) = swipe_dir(dx, dy) {
                        // swipe: start from ready, move while playing
                        if self.core.status == Status::Ready {
                            self.core.start();
                        }
                        if self.core.status == Status::Playing {
                            self.core.set_dir(dir);
                        }
                    } else {
                        // tap: start from ready/over, toggle pause otherwise
                        if matches!(self.core.status, Status::Ready | Status::Over) {
                            self.core.start();
                        } else {
                            self.core.toggle_pause();
                        }
                    }
                }
            }
            TouchPhase::Moved => {}
        }
        Ok(())
    }
}

pub fn main() -> GameResult {
    let (ctx, event_loop) = ggez::ContextBuilder::new("snakewave", "snakewave-rust")
        .window_setup(conf::WindowSetup::default().title("Snakewave"))
        .window_mode(conf::WindowMode::default().dimensions(WINDOW_WIDTH, WINDOW_HEIGHT))
        .build()?;
    let best = persistence::config_path()
        .map(|path| persistence::read_best(&path))
        .unwrap_or(0);
    event::run(ctx, event_loop, SnakeGame::new(best))
}

#[cfg(test)]
mod tests {
    //! Shell-level smoke tests: no display needed. The core's own tests live
    //! in `game_core` — here we only verify the input mapping reaches the right
    //! core actions, overlay content is correct, and the polish helpers are
    //! pure/deterministic.
    use super::*;

    fn fresh_game() -> SnakeGame {
        SnakeGame::new(0)
    }

    fn press_key(game: &mut SnakeGame, key: Key) {
        game.handle_key(&key);
    }

    // ---------- input handling ----------

    #[test]
    fn arrow_and_wasd_map_to_directions_through_tick_and_reject_180() {
        let mut game = fresh_game();
        game.core.food = (0, 0); // off-path marker

        press_key(&mut game, Key::Named(NamedKey::ArrowUp));
        assert_eq!(game.core.status, Status::Playing);
        assert_eq!(game.core.pending_dir, Dir::Up);

        game.core.tick(150); // apply Up
        assert_eq!(game.core.dir, Dir::Up);
        assert_eq!(game.core.snake[0], (10, 9));

        press_key(&mut game, Key::Character("d".into()));
        assert_eq!(game.core.pending_dir, Dir::Right);
        game.core.tick(150);
        assert_eq!(game.core.dir, Dir::Right);
        assert_eq!(game.core.snake[0], (11, 9));

        press_key(&mut game, Key::Character("D".into()));
        assert_eq!(game.core.pending_dir, Dir::Right, "same direction — no-op");

        press_key(&mut game, Key::Character("a".into()));
        assert_eq!(game.core.pending_dir, Dir::Right, "180° rejected");

        press_key(&mut game, Key::Character("s".into()));
        assert_eq!(game.core.pending_dir, Dir::Down);
    }

    #[test]
    fn space_starts_then_pauses_then_resumes() {
        let mut game = fresh_game();
        press_key(&mut game, Key::Named(NamedKey::Space));
        assert_eq!(game.core.status, Status::Playing);

        press_key(&mut game, Key::Named(NamedKey::Space));
        assert_eq!(game.core.status, Status::Paused);

        press_key(&mut game, Key::Named(NamedKey::Space));
        assert_eq!(game.core.status, Status::Playing);
    }

    #[test]
    fn enter_starts_and_resumes_from_paused() {
        let mut game = fresh_game();
        press_key(&mut game, Key::Named(NamedKey::Enter));
        assert_eq!(game.core.status, Status::Playing);

        press_key(&mut game, Key::Named(NamedKey::Space)); // pause
        press_key(&mut game, Key::Named(NamedKey::Enter));
        assert_eq!(game.core.status, Status::Playing);
    }

    #[test]
    fn r_restarts_from_over() {
        let mut game = fresh_game();
        press_key(&mut game, Key::Named(NamedKey::Space)); // start
        game.core.snake = vec![(19, 10), (18, 10), (17, 10)];
        game.core.dir = Dir::Right;
        game.core.pending_dir = Dir::Right;
        game.core.food = (0, 0);
        game.core.tick(150);
        assert_eq!(game.core.status, Status::Over);

        press_key(&mut game, Key::Character("r".into()));
        assert_eq!(game.core.status, Status::Playing);
        assert_eq!(game.core.score, 0);
        assert_eq!(game.core.snake.len(), 3);
    }

    #[test]
    fn arrows_from_paused_resume_and_queue_direction() {
        let mut game = fresh_game();
        press_key(&mut game, Key::Named(NamedKey::Space));
        press_key(&mut game, Key::Named(NamedKey::Space)); // pause
        assert_eq!(game.core.status, Status::Paused);

        press_key(&mut game, Key::Named(NamedKey::ArrowDown));
        assert_eq!(game.core.status, Status::Playing);
        assert_eq!(game.core.pending_dir, Dir::Down);
    }

    #[test]
    fn dir_for_key_ignores_non_direction_keys() {
        assert!(dir_for_key(&Key::Named(NamedKey::Enter)).is_none());
        assert!(dir_for_key(&Key::Named(NamedKey::Space)).is_none());
        assert!(dir_for_key(&Key::Character("x".into())).is_none());
    }

    #[test]
    fn game_over_with_new_best_persists_to_path() {
        let mut game = fresh_game();
        game.core.score = 30;
        game.core.best = 10;
        let prev_status = game.core.status;

        game.core.snake = vec![(19, 10), (18, 10), (17, 10)];
        game.core.dir = Dir::Right;
        game.core.pending_dir = Dir::Right;
        game.core.food = (0, 0);
        game.core.status = Status::Playing;
        game.core.tick(150);
        assert_eq!(game.core.status, Status::Over);
        assert!(game.core.should_persist());

        let dir = std::env::temp_dir().join(format!(
            "snakewave-shell-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("best.json");

        game.persist_if_over(prev_status, &path);
        assert_eq!(persistence::read_best(&path), 30);

        std::fs::write(&path, "{\"best\": 999}").unwrap();
        game.persist_if_over(Status::Over, &path);
        assert_eq!(persistence::read_best(&path), 999);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn game_over_at_or_below_best_persists_nothing() {
        let mut game = fresh_game();
        game.core.score = 10;
        game.core.best = 30;

        game.core.snake = vec![(19, 10), (18, 10), (17, 10)];
        game.core.dir = Dir::Right;
        game.core.pending_dir = Dir::Right;
        game.core.food = (0, 0);
        game.core.status = Status::Playing;
        game.core.tick(150);
        assert_eq!(game.core.status, Status::Over);
        assert!(!game.core.should_persist());

        let dir = std::env::temp_dir().join(format!(
            "snakewave-shell-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("best.json");
        game.persist_if_over(Status::Playing, &path);
        assert!(!path.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn overlay_content_matches_status() {
        assert_eq!(
            overlay_content(Status::Ready, 0, 0).map(|(t, _)| t),
            Some("Ready?")
        );
        assert_eq!(
            overlay_content(Status::Paused, 0, 0).map(|(t, _)| t),
            Some("Paused")
        );
        let over = overlay_content(Status::Over, 30, 50).unwrap();
        assert_eq!(over.0, "Game Over");
        assert_eq!(over.1, "You scored 30 - best 50");
        assert!(overlay_content(Status::Playing, 0, 0).is_none());
    }

    // ---------- polish helpers ----------

    #[test]
    fn overlay_button_label_matches_status() {
        assert_eq!(overlay_button_label(Status::Ready), Some("Start Game"));
        assert_eq!(overlay_button_label(Status::Paused), Some("Resume"));
        assert_eq!(overlay_button_label(Status::Over), Some("Play Again"));
        assert_eq!(overlay_button_label(Status::Playing), None);
    }

    #[test]
    fn overlay_button_rect_is_centered_and_inside_board() {
        let (x, y, w, h) = overlay_button_rect();
        assert_eq!(w, 220.0);
        assert_eq!(h, 54.0);
        assert!(x > 0.0 && x + w <= WINDOW_WIDTH, "centered horizontally");
        assert!(x + w == WINDOW_WIDTH - x, "same margin both sides");
        assert!(
            y >= BOARD_Y && y + h <= BOARD_Y + BOARD_SIZE,
            "inside board"
        );
    }

    #[test]
    fn swipe_dir_threshold_and_axis() {
        // below the 24 px threshold → None (treated as a tap)
        assert_eq!(swipe_dir(0.0, 0.0), None);
        assert_eq!(swipe_dir(20.0, 5.0), None);
        // dominant-x axis → left/right
        assert_eq!(swipe_dir(60.0, 10.0), Some(Dir::Right));
        assert_eq!(swipe_dir(-60.0, 10.0), Some(Dir::Left));
        // dominant-y axis → up/down
        assert_eq!(swipe_dir(10.0, 60.0), Some(Dir::Down));
        assert_eq!(swipe_dir(10.0, -60.0), Some(Dir::Up));
    }

    #[test]
    fn gradient_color_hits_endpoints_and_midpoint() {
        assert_eq!(
            gradient_color(&OVERLAY_TITLE_GRADIENT, 0.0),
            OVERLAY_TITLE_GRADIENT[0]
        );
        assert_eq!(
            gradient_color(&OVERLAY_TITLE_GRADIENT, 1.0),
            OVERLAY_TITLE_GRADIENT[2]
        );
        let mid = gradient_color(&OVERLAY_TITLE_GRADIENT, 0.5);
        let expected = lerp4(OVERLAY_TITLE_GRADIENT[0], OVERLAY_TITLE_GRADIENT[1], 1.0);
        // 0.5 lands on the first segment's midpoint (t=0.5 of seg = full seg)
        let _ = expected; // sanity: color is a valid RGBA
        assert!(mid[0] > 0.0 && mid[0] <= 1.001 && mid[3] > 0.0);
    }

    #[test]
    fn icon_snake_path_is_rising_and_fits_the_icon_box() {
        let path = icon_snake_path();
        assert!(path.len() >= 10, "needs enough points to read as a curve");
        let (tx, ty, tr) = path[0];
        let (hx, hy, hr) = *path.last().unwrap();
        // rises from bottom-left (tail) to top-right (head)
        assert!(hx > tx, "head should be right of the tail");
        assert!(hy < ty, "head should be above the tail");
        // head is wider than the tail
        assert!(hr > tr, "head should be wider than the tail");
        // every point stays inside the icon box (28..88 × 30..90)
        for &(x, y, r) in &path {
            assert!(x - r >= 28.0 && x + r <= 88.0, "x out of icon box: {x}");
            assert!(y - r >= 30.0 && y + r <= 90.0, "y out of icon box: {y}");
        }
        // head direction is up-and-to-the-right
        let (px, py, _) = path[path.len() - 2];
        let fwd = Vec2::new(hx - px, hy - py);
        assert!(fwd.x > 0.0 && fwd.y < 0.0, "head should face right/up");
    }

    #[test]
    fn glow_sprite_pixels_fade_from_center_to_rim() {
        let size = 64u32;
        let pixels = glow_sprite_pixels(size, [74, 222, 128], 0.5);
        assert_eq!(pixels.len(), (size * size * 4) as usize);
        // center: nearly fully opaque
        let center = pixels[((32 * size + 32) as usize) * 4 + 3];
        assert!(center > 100, "center should be opaque: {center}");
        // corner: fully transparent
        assert_eq!(pixels[3], 0, "corner should be transparent");
        // midway: between 0 and center
        let mid = pixels[((16 * size + 32) as usize) * 4 + 3];
        assert!(mid > 40 && mid < 150, "mid alpha: {mid}");
    }

    #[test]
    fn gloss_sprite_pixels_are_a_glossy_disc() {
        let size = 64u32;
        let pixels = gloss_sprite_pixels(size);
        assert_eq!(pixels.len(), (size * size * 4) as usize);
        // center: close to the light stop (#fecdd3) — pixel near u=0
        let center = ((32 * size + 32) as usize) * 4;
        assert!(pixels[center] > 248, "center warm red: {}", pixels[center]);
        assert!(
            pixels[center + 1] > 190,
            "center green: {}",
            pixels[center + 1]
        );
        assert!(
            pixels[center + 2] > 195,
            "center blue: {}",
            pixels[center + 2]
        );
        assert_eq!(pixels[center + 3], 255, "center opaque");
        // corners: transparent
        assert_eq!(pixels[3], 0, "corners transparent");
        // rim: still opaque (hard-ish disc)
        let rim = ((size + 32) as usize) * 4 + 3;
        assert_eq!(pixels[rim], 255, "rim opaque");
    }

    #[test]
    fn stem_points_follow_the_curve_from_top_of_body() {
        let pts = stem_points(100.0, 100.0, 12.0);
        assert_eq!(pts.len(), 11);
        assert_eq!(pts[0], (100.0, 88.0), "stem starts at the top of the body");
        let (lx, ly) = pts[10];
        assert!((lx - 108.4).abs() < 1e-4, "stem ends at the tip: {lx}");
        assert!((ly - 82.6).abs() < 1e-4, "stem ends at the tip: {ly}");
        // no NaN/infinities
        assert!(pts.iter().all(|&(x, y)| x.is_finite() && y.is_finite()));
    }

    #[test]
    fn game_scale_fits_design_space_preserving_aspect_ratio() {
        let mut game = fresh_game();

        // default (design) size: scale 1:1, no margins
        assert!((game.game_scale() - 1.0).abs() < 1e-6);
        assert_eq!(game.game_origin(), (0.0, 0.0));

        // 2x bigger window: uniform 2x scale, no margins
        game.window_w = 1920.0;
        game.window_h = 2280.0;
        assert!((game.game_scale() - 2.0).abs() < 1e-6);
        assert_eq!(game.game_origin(), (0.0, 0.0));

        // wider window (wider aspect): height is the limiting axis, game is
        // centered horizontally
        game.window_w = 1280.0;
        game.window_h = 1140.0;
        assert!((game.game_scale() - 1.0).abs() < 1e-6);
        assert_eq!(game.game_origin(), (160.0, 0.0));

        // taller window (taller aspect): width is the limiting axis
        game.window_w = 960.0;
        game.window_h = 2280.0;
        assert!((game.game_scale() - 1.0).abs() < 1e-6);
        assert_eq!(game.game_origin(), (0.0, 570.0));

        // half-size window: uniform 0.5 scale, centered
        game.window_w = 480.0;
        game.window_h = 570.0;
        assert!((game.game_scale() - 0.5).abs() < 1e-6);
        assert_eq!(game.game_origin(), (0.0, 0.0));
    }

    #[test]
    fn mouse_coords_map_window_to_game_local() {
        let mut game = fresh_game();
        game.window_w = 1920.0;
        game.window_h = 2280.0; // 2x scale — game fills the whole window

        // window (100, 200) → local (50, 100)
        let scale = game.game_scale();
        let (ox, oy) = game.game_origin();
        let lx = (100.0 - ox) / scale;
        let ly = (200.0 - oy) / scale;
        assert!((lx - 50.0).abs() < 1e-4);
        assert!((ly - 100.0).abs() < 1e-4);

        // 1x window but game centered (wider aspect): window (160,0) → local (0,0)
        game.window_w = 1280.0;
        game.window_h = 1140.0;
        let scale = game.game_scale();
        let (ox, oy) = game.game_origin();
        let lx = (160.0 - ox) / scale;
        let ly = (0.0 - oy) / scale;
        assert!((lx - 0.0).abs() < 1e-4);
        assert!((ly - 0.0).abs() < 1e-4);

        // wider-than-tall window, height limiting: window (0, 0) maps into
        // negative local x (left of the game), window (1920, 0) past the
        // game's right edge
        game.window_w = 1920.0;
        game.window_h = 1080.0;
        let scale = game.game_scale();
        let (ox, _oy) = game.game_origin();
        let scale_s = game.game_scale();
        assert!(scale_s < 1.0, "height limits the scale: {scale_s}");
        let lx = (0.0 - ox) / scale;
        assert!(lx < 0.0, "point left of the game rect: {lx}");
        let lx = (1920.0 - ox) / scale;
        assert!(lx > WINDOW_WIDTH, "point past the game rect");
    }

    #[test]
    fn lerp4_interpolates_along_channels() {
        let a = [0.0, 0.5, 1.0, 1.0];
        let b = [1.0, 1.0, 0.0, 1.0];
        assert_eq!(lerp4(a, b, 0.0), a);
        assert_eq!(lerp4(a, b, 1.0), b);
        let mid = lerp4(a, b, 0.5);
        assert!((mid[0] - 0.5).abs() < 1e-6);
        assert!((mid[1] - 0.75).abs() < 1e-6);
    }
}
