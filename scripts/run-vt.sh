#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: ./scripts/run-vt.sh [options] [-- compositor-args...]

Runs the compositor directly on DRM/KMS from a real Linux virtual terminal.

Options:
  --feature <name>      Session feature: session_logind (default), session_libseat, none
  --drm-device <path>   Explicit DRM device (for example /dev/dri/card1)
  --release             Run cargo in release mode
  -h, --help            Show this help
EOF
}

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "${script_dir}/.." && pwd)"
compositor_dir="${repo_root}/compositor"

session_feature="${COMPOSITOR_SESSION_FEATURE:-session_logind}"
drm_device="${COMPOSITOR_DRM_DEVICE:-}"
release_mode=0
compositor_args=()

while [[ $# -gt 0 ]]; do
  case "$1" in
    --feature)
      session_feature="${2:-}"
      shift 2
      ;;
    --drm-device)
      drm_device="${2:-}"
      shift 2
      ;;
    --release)
      release_mode=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    --)
      shift
      compositor_args+=("$@")
      break
      ;;
    *)
      compositor_args+=("$1")
      shift
      ;;
  esac
done

if [[ "$(uname -s)" != "Linux" ]]; then
  echo "error: run this on a Linux target (bare VT), not on macOS." >&2
  exit 1
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo is not installed or not in PATH." >&2
  exit 1
fi

if [[ -n "${DISPLAY:-}" || -n "${WAYLAND_DISPLAY:-}" ]]; then
  echo "error: graphical session detected (DISPLAY/WAYLAND_DISPLAY set)." >&2
  echo "Switch to a bare VT first (for example Ctrl+Alt+F2), then rerun." >&2
  exit 1
fi

tty_path="$(tty 2>/dev/null || true)"
if [[ "${tty_path}" != /dev/tty* ]]; then
  echo "error: current terminal is '${tty_path:-unknown}', not a Linux VT (/dev/ttyN)." >&2
  echo "Switch to a bare VT first (for example Ctrl+Alt+F2), then rerun." >&2
  exit 1
fi

case "${session_feature}" in
  session_logind|session_libseat|none) ;;
  *)
    echo "error: unknown --feature '${session_feature}'." >&2
    echo "Choose one of: session_logind, session_libseat, none" >&2
    exit 1
    ;;
esac

cargo_cmd=(cargo run)
if [[ "${release_mode}" -eq 1 ]]; then
  cargo_cmd+=(--release)
fi
if [[ "${session_feature}" != "none" ]]; then
  cargo_cmd+=(--features "${session_feature}")
fi
cargo_cmd+=(-- --backend drm)
if [[ "${#compositor_args[@]}" -gt 0 ]]; then
  cargo_cmd+=("${compositor_args[@]}")
fi

if [[ "${session_feature}" == "none" ]] && [[ "$(id -u)" -ne 0 ]]; then
  echo "warning: --feature none requires root or CAP_SYS_ADMIN to open /dev/dri/card*." >&2
  echo "         Either run as root (sudo) or use --feature session_logind / session_libseat." >&2
fi

echo "Launching compositor on DRM backend from ${tty_path}..."
echo "Session feature: ${session_feature}"
if [[ -n "${drm_device}" ]]; then
  echo "DRM device: ${drm_device}"
fi

cd "${compositor_dir}"
if [[ -n "${drm_device}" ]]; then
  COMPOSITOR_BACKEND=drm \
  COMPOSITOR_DRM_DEVICE="${drm_device}" \
  exec "${cargo_cmd[@]}"
else
  COMPOSITOR_BACKEND=drm \
  exec "${cargo_cmd[@]}"
fi
