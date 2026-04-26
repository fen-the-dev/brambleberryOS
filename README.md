# brambleberryOS

An open, web-first Linux operating system. Thin Rust/Wayland compositor, web renderer as the shell surface, PWAs as apps, web components as extensions.

**Website:** [lucaswolford.github.io/brambleberryOS](https://lucaswolford.github.io/brambleberryOS/)

See [DESIGN.md](DESIGN.md) for the full architectural thesis.

## Repo layout

| Path | Purpose |
|------|---------|
| `compositor/` | Rust Wayland compositor (smithay) |
| `shell/` | Web shell components (planned) |
| `extensions/` | Built-in web component extensions (planned) |
| `website/` | Project landing page |
| `docs/` | Long-form docs |

## Local dev setup (macOS)

The compositor depends on Linux-only system libraries (`libudev`, `libwayland`, `libinput`, etc.) and cannot be built natively on macOS. We build it inside an OrbStack Linux VM that mounts the macOS home directory at the same path, so the working tree is shared and `target/` lives in the repo as usual.

### 1. Install OrbStack

[OrbStack](https://orbstack.dev) — a lightweight Linux VM and container runtime for macOS.

### 2. Create the Linux VM

```sh
orb create ubuntu devvm
```

Any recent Ubuntu works; this repo has been built against Ubuntu questing on arm64. The VM name `devvm` is referenced throughout the docs and build commands — keep it.

### 3. Install the toolchain inside the VM

```sh
orb run -m devvm bash -lc '
  sudo apt update &&
  sudo apt install -y \
    build-essential pkg-config \
    libudev-dev libsystemd-dev libdbus-1-dev \
    libwayland-dev libxkbcommon-dev libinput-dev \
    libgbm-dev libegl-dev libgles-dev libgl-dev &&
  curl --proto =https --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
'
```

Rust 1.95+ is what the project has been built against.

### 4. Build the compositor

From the macOS shell, in the repo root:

```sh
cd compositor
orb run -m devvm cargo build
```

The first build pulls and compiles smithay's tree (~5 min). Subsequent builds are incremental.

> **Important:** never run plain `cargo` from macOS against `compositor/` — `libudev-sys`'s build script will fail because pkg-config can't find `libudev` on Darwin. Always prefix with `orb run -m devvm`.

### 5. Run it (recommended: RDP)

The most reliable GUI path on macOS is XRDP instead of XQuartz forwarding.

One-time setup:

```sh
./scripts/setup-rdp-dev.sh
```

Daily start:

```sh
./scripts/start-rdp-dev.sh
```

Then open Microsoft Remote Desktop and connect to `localhost:3389`.
Inside the RDP terminal, run:

```sh
cd /path/to/brambleberryOS/compositor
cargo run
```

Or use the tmux helper for a full dev session (compositor + demo client):

```sh
cd /path/to/brambleberryOS
./scripts/dev-session.sh
```

Useful options:

```sh
./scripts/dev-session.sh --no-demo
./scripts/dev-session.sh --display wayland-1 --demo-cmd weston-simple-shm
```

### 5a. Optional: XQuartz path

If you want to try direct X11 forwarding instead:

```sh
brew install --cask xquartz
open -a XQuartz
xhost +localhost
./scripts/run-dev.sh
```

This path is useful for quick experiments, but can render a white window depending on Mesa/XQuartz behavior.

### 6. Run on a real TTY (bare VT, DRM/KMS)

This is the path where the compositor owns the display directly (not nested inside KDE/X11/RDP).

On your Linux target machine:

1. Switch to a Linux VT (for example `Ctrl+Alt+F2`) and log in there.
2. Stop your display manager so it releases the GPU (example: `sudo systemctl stop sddm`).
3. Start the compositor on DRM:

```sh
cd /path/to/brambleberryOS
./scripts/run-vt.sh
```

Useful variants:

```sh
./scripts/run-vt.sh --release
./scripts/run-vt.sh --feature session_libseat
./scripts/run-vt.sh --drm-device /dev/dri/card1
```

The script refuses to run from nested desktop sessions and requires a real `/dev/ttyN`.

## Steam Deck

The Steam Deck running mainline Linux is the primary deployment target. Cross-compilation and deployment instructions will land here once the M0 milestone is complete.
