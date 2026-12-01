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

For packaged artifacts (binary + README + license texts):

```sh
scripts/package.sh linux     # → dist/snakewave-<version>-linux-<arch>.tar.gz
scripts/package.sh windows   # → dist/snakewave-<version>-windows-<arch>.zip
```

### Releasing

Releases are built and published by CI (`.github/workflows/release.yml`)
when a `v*` tag is pushed. To cut a release:

1. Bump `version` in `crates/snakewave/Cargo.toml`.
2. Merge to the default branch.
3. `git tag v<version> && git push origin v<version>` — CI builds both
   artifacts and creates the GitHub release. The workflow enforces that
   the tag equals the Cargo.toml version (failing the build otherwise).

For each artifact, CI also generates a SHA-256 checksum of the executable
(`snakewave.sha256` for Linux, `snakewave.exe.sha256` for Windows) and
attaches it to the release. Verify a download with:

```sh
sha256sum -c snakewave.sha256      # next to the extracted executable
sha256sum -c snakewave.exe.sha256
```

(the `.sha256` file contains `<hash>  <executable-name>` — run it next to the
extracted executable, or compare the hash by hand.)

### Windows (native build)

On a machine with Windows, nothing special is needed:

```sh
cargo build --release
# → target/release/snakewave.exe
```

You need two things:

- Rust via [rustup](https://rustup.rs/) — the
  [`rust-toolchain.toml`](rust-toolchain.toml) pins the toolchain
  (1.100.0), which rustup installs automatically.
- The MSVC linker — install Visual Studio Build Tools with the **C++**
  workload (or a full Visual Studio with the C++ workload). The default
  Windows target (`x86_64-pc-windows-msvc`) links with `link.exe` from
  MSVC. A pure-Rust toolchain without Build Tools will compile but fail
  at link time.

The [`.cargo/config.toml`](.cargo/config.toml) linker setting only applies
to the cross-compiled `x86_64-pc-windows-gnu` target below and is ignored
on a native Windows build.

### Windows (cross-compiled from Linux)

Windows binaries are also cross-compiled from Linux for
`x86_64-pc-windows-gnu` using mingw-w64:

```sh
rustup target add x86_64-pc-windows-gnu   # one-time
cargo build --release --target x86_64-pc-windows-gnu
# → target/x86_64-pc-windows-gnu/release/snakewave.exe
```

Requirements: the rustup target above, plus a working
`x86_64-w64-mingw32-gcc` cross-compiler on the host (the
[`.cargo/config.toml`](.cargo/config.toml) wires the linker). The
generated `.exe` is compile-verified only — it has not been run on Windows.

## Windows: blocked by Smart App Control / SmartScreen

Windows may refuse to start a freshly built `snakewave.exe` with a message
along the lines of:

> "Smart App Control has blocked this app"

This is expected for an unsigned, low-reputation project: Microsoft's
reputation system does not trust code with no publisher certificate. The
message does **not** mean the app is harmful — it means the Windows binary
is not signed by a recognized publisher, so it is not trusted on a fresh
machine.

There are exactly two temporary options:

1. **Build from source (safest)** — clone the repository and run
   `cargo build --release` (or `scripts/package.sh windows`). You then trust
   exactly the code you compiled yourself — nothing else needs to be trusted.
2. **Developer self-signing (not recommended)** — sign the `.exe` with your own
   certificate. This can help on your own machine, but it is **not a fix**: a
   self-signed certificate does not grant the Microsoft reputation the app
   needs, and on other machines — and on fresh Windows installations — the app
   is still treated as untrusted (or blocked). Use it at your own risk.

The reliable options are building from source or having a **CA-issued Code
Signing certificate** from a trusted issuer. Do **not** rely on signing a
downloaded `.exe` and do **not** run random executable files from the internet —
downloading and running unknown `.exe` files is how malicious code gets on
machines. Only run executables you built yourself or that carry a publisher
certificate from a trusted issuer.

### Developer signing (not recommended)

If you choose to self-sign, the minimum needed is a signing certificate and a
`signtool.exe`. This is a workaround for your own machine, not a supported way
to distribute the app — do not rely on it, and do not treat it as a substitute
for building from source or obtaining a CA-issued certificate.

**1. Get `signtool.exe`.** The full Windows SDK installer is overkill. Instead:

- during the Windows SDK install, select **only** **Windows SDK Signing Tools
  for Desktop Apps** (deselect headers, libraries, debuggers and other modules);
- or install the `Microsoft.Windows.SDK.BuildTools` NuGet package (CI/CD-friendly);
- or check whether it is already on the disk — it may sit in
  `C:\Program Files (x86)\Windows Kits\10\bin\...` — find it with
  `where /R "C:\Program Files (x86)\Windows Kits" signtool.exe`;
- or use a third-party Authenticode tool such as `osslsigncode` (on Windows,
  native `SignTool` remains the standard).

Verify it with `signtool.exe /?` from the `bin` directory of the appropriate
version and architecture (e.g.
`C:\Program Files (x86)\Windows Kits\10\bin\10.0.xxxxx.0\x64\signtool.exe`).

**2. Get or create a signing certificate** (the certificate must carry the
private key).

- For your own machine / tests, create a self-signed test certificate in
  PowerShell (as administrator):

  ```powershell
  New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=TestSigner" -CertStoreLocation Cert:\CurrentUser\My
  ```

  Verify it appeared with its thumbprint:

  ```powershell
  Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert
  ```

  A self-signed certificate only works on your own machine after it has been
  added to the trusted store — systems on other computers still treat it as
  untrusted.
- For other users, you need a **Code Signing** certificate issued by a trusted
  Certificate Authority — covering other machines is what the CA does for you;
  a self-signed certificate does not.

**3. Sign the `.exe` with SHA-256 and a timestamp** (cmd):

```cmd
signtool.exe sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /a "C:\path\to\snakewave.exe"
```

- With a `.pfx` certificate file, use `/f file.pfx` (optionally `/p password`)
  instead of `/a`.
- Keep `/td` **after** `/tr` — the timestamp request must precede the hash
  algorithm selection.
- Success looks like a `Successfully signed` message with no timestamp error.

**4. Verify the signature**:

```cmd
signtool.exe verify /pa /v "C:\path\to\snakewave.exe"
```

The verification section should report the signature details and the result of
the check (with a self-signed certificate, make sure it lives in the trusted
store on the machine you are verifying).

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

The only runtime file is the best score (JSON, atomic write via temp file + rename):

- Windows: **`%APPDATA%\snakewave\best.json`** (falling back to
  `%USERPROFILE%\AppData\Roaming\snakewave\best.json`)
- Linux/macOS: **`~/.config/snakewave/best.json`**

Reads are tolerant — a missing or invalid file yields `0`, and the game keeps
running either way (persistence is skipped when no config directory can be
resolved). No other configuration is required.

## Development

```sh
cargo test --workspace      # 46 tests (game_core + snakewave)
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

- Linux builds are verified by running the game.
- Windows: native build is covered by `cargo check` only (the native-exe
  link and run have not been executed here); cross-compiled
  `x86_64-pc-windows-gnu` binaries are compile-verified (built and inspected,
  not run). Other platforms are untested.
- No installer packaging is included — the build is a plain
  `cargo build --release` plus the tarball/zip script above. (CI does build
  and publish release artifacts on tags — see the Releasing section.)
- High-DPI displays are unverified — the layout is internally consistent
  (physical pixels), but it has only been tested on a 1× display.

## Credits

Snakewave was created with the assistance of the model behind
[inkling-2-mini](https://thinkingmachines.ai/news/inkling-2-mini/), running on
[basalt.jgulfo.com](https://basalt.jgulfo.com/), on the following hardware:

- **GPU** — GeForce RTX 5060 Ti, 16 GB VRAM
- **CPU** — i5 12600K
- **RAM** — 32 GB DDR4

## License

Snakewave is dual-licensed under either
[Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.

The bundled release binary (via `scripts/package.sh`) ships `README.md` and
both license texts alongside the executable. Third-party dependencies keep
their own licenses — see their crate listings in
[`Cargo.toml`](crates/snakewave/Cargo.toml) and the upstream crates.
