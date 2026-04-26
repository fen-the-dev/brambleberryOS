#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "${script_dir}/.." && pwd)"
machine="${ORB_MACHINE:-devvm}"

if ! command -v orb >/dev/null 2>&1; then
  echo "error: orb CLI is not installed or not in PATH" >&2
  exit 1
fi

echo "Installing XRDP desktop dependencies in OrbStack machine '${machine}'..."

orb run -m "${machine}" bash -lc '
  set -euo pipefail
  export DEBIAN_FRONTEND=noninteractive

  sudo apt update
  sudo apt install -y xrdp xorgxrdp xfce4 xfce4-terminal dbus-x11 tmux weston wayland-utils

  echo "startxfce4" > "${HOME}/.xsession"
  chmod 0644 "${HOME}/.xsession"

  sudo systemctl enable xrdp
  sudo systemctl restart xrdp
'

user_name="$(orb run -m "${machine}" whoami | tr -d '\r\n')"
password_state="$(orb run -m "${machine}" bash -lc 'passwd -S "$(whoami)" 2>/dev/null | awk "{print \$2}"' | tr -d '\r\n' || true)"

echo
echo "XRDP is ready on ${machine}."
echo "Connect from Microsoft Remote Desktop to: localhost:3389"
echo "Username: ${user_name}"

if [ "${password_state}" = "NP" ] || [ -z "${password_state}" ]; then
  echo "No Linux password is set yet. Set one with:"
  echo "  orb run -m ${machine} bash -lc 'sudo passwd \"\$(whoami)\"'"
fi

echo
echo "After logging into RDP, run inside the RDP terminal:"
echo "  cd ${repo_root}/compositor"
echo "  cargo run"
