# brambleberryOS — agent instructions

## Build environment

Never run `cargo` directly on macOS against `compositor/`. `libudev-sys` will fail because pkg-config can't find `libudev` on Darwin. Always build inside the OrbStack Linux VM:

```sh
orb run -m devvm cargo build          # debug
orb run -m devvm cargo run            # run (winit backend, forwarded to mac display)
orb run -m devvm cargo build --release
```

The machine name is `devvm` (the default; override with `ORB_MACHINE`). Use `scripts/run-dev.sh` for a one-liner that sets the right Mesa/X11 env vars automatically.

## Project overview

brambleberryOS is a Wayland compositor targeting Linux bare-metal (primary: Steam Deck). The compositor lives in `compositor/` and is built with [smithay](https://github.com/Smithay/smithay) 0.3.

**Backends** (selected at runtime via `--backend=<name>` or `COMPOSITOR_BACKEND`):
- `winit` (default) — runs nested inside an X11/Wayland session; used for dev on macOS via OrbStack
- `drm` — takes over the display directly via DRM/KMS; requires a bare VT and a session backend feature

**Session features** (Cargo features, off by default):
- `session_logind` — logind/systemd-based privilege escalation (preferred on modern distros)
- `session_libseat` — libseat-based privilege escalation (lighter alternative)
- neither — DRM only works as root

## Key scripts

| Script | Purpose |
|---|---|
| `scripts/run-dev.sh` | Run compositor in OrbStack VM with correct Mesa env vars |
| `scripts/setup-rdp-dev.sh` | One-time: install XRDP + Xfce4 in the VM |
| `scripts/start-rdp-dev.sh` | Daily: start XRDP so you can connect via Microsoft Remote Desktop |
| `scripts/dev-session.sh` | tmux session: compositor pane + demo Wayland client pane |
| `scripts/run-vt.sh` | Run on real hardware from a bare Linux VT using the DRM backend |

## Conventions

- Single-threaded; uses `Rc<RefCell<...>>` throughout (smithay 0.3 design)
- All DRM/session code is gated `#[cfg(target_os = "linux")]`
- `State::needs_redraw` is the single source of truth for pending redraws; set it on every `wl_surface.commit`

