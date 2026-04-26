#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: ./scripts/dev-session.sh [options]

Starts a tmux development session for the compositor.

Options:
  --session <name>    tmux session name (default: brambleberry-dev)
  --display <name>    Wayland display for demo client (default: wayland-0)
  --demo-cmd <cmd>    Demo command to run in second pane (default: weston-simple-shm)
  --no-demo           Only start compositor pane
  -h, --help          Show this help
EOF
}

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "${script_dir}/.." && pwd)"
compositor_dir="${repo_root}/compositor"

session_name="${DEV_SESSION_NAME:-brambleberry-dev}"
display_name="${WAYLAND_DISPLAY_NAME:-wayland-0}"
demo_cmd="${DEV_DEMO_CMD:-weston-simple-shm}"
start_demo=1

while [[ $# -gt 0 ]]; do
  case "$1" in
    --session)
      session_name="${2:-}"
      shift 2
      ;;
    --display)
      display_name="${2:-}"
      shift 2
      ;;
    --demo-cmd)
      demo_cmd="${2:-}"
      shift 2
      ;;
    --no-demo)
      start_demo=0
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "error: unknown option '$1'" >&2
      usage >&2
      exit 1
      ;;
  esac
done

if [[ "$(uname -s)" != "Linux" ]]; then
  echo "error: run this inside the devvm Linux/RDP terminal, not on macOS." >&2
  exit 1
fi

if ! command -v tmux >/dev/null 2>&1; then
  echo "error: tmux is not installed. Run ./scripts/setup-rdp-dev.sh first." >&2
  exit 1
fi

if ! command -v wayland-info >/dev/null 2>&1 && [[ "${start_demo}" -eq 1 ]]; then
  echo "error: wayland-utils is not installed. Install it with: sudo apt install -y wayland-utils weston" >&2
  exit 1
fi

if tmux has-session -t "${session_name}" 2>/dev/null; then
  echo "Reusing existing tmux session '${session_name}'..."
  exec tmux attach -t "${session_name}"
fi

echo "Creating tmux session '${session_name}'..."

tmux new-session -d -s "${session_name}" -c "${compositor_dir}"
tmux send-keys -t "${session_name}:0.0" "cargo run" C-m

if [[ "${start_demo}" -eq 1 ]]; then
  tmux split-window -v -t "${session_name}:0.0" -c "${compositor_dir}"
  tmux send-keys -t "${session_name}:0.1" "while ! WAYLAND_DISPLAY=${display_name} wayland-info >/dev/null 2>&1; do sleep 0.2; done; WAYLAND_DISPLAY=${display_name} ${demo_cmd}" C-m
  tmux select-layout -t "${session_name}:0" even-vertical
fi

echo "Attaching to tmux session '${session_name}'."
exec tmux attach -t "${session_name}"
