# brambleberryOS

An open, web-first Linux operating system. Thin Rust/Wayland compositor, web renderer as the shell surface, PWAs as apps, web components as extensions.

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

### 5. Run it

The compositor uses the winit backend and opens a nested window from inside the VM. OrbStack forwards GUI windows to macOS, so:

```sh
orb run -m devvm cargo run
```

…produces a window on the Mac desktop. The compositor prints its Wayland socket name on startup (e.g. `wayland-1`). To smoke-test it with a real client running inside the same VM:

```sh
orb run -m devvm bash -lc 'sudo apt install -y weston && WAYLAND_DISPLAY=wayland-1 weston-terminal'
```

## Steam Deck

The Steam Deck running mainline Linux is the primary deployment target. Cross-compilation and deployment instructions will land here once the M0 milestone is complete.
