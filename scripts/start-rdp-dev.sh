#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "${script_dir}/.." && pwd)"
machine="${ORB_MACHINE:-devvm}"

if ! command -v orb >/dev/null 2>&1; then
  echo "error: orb CLI is not installed or not in PATH" >&2
  exit 1
fi

echo "Ensuring XRDP service is running in OrbStack machine '${machine}'..."

orb run -m "${machine}" bash -lc '
  set -euo pipefail

  if ! command -v xrdp >/dev/null 2>&1; then
    echo "error: xrdp is not installed. Run ./scripts/setup-rdp-dev.sh first." >&2
    exit 2
  fi

  if [ ! -f "${HOME}/.xsession" ]; then
    echo "startxfce4" > "${HOME}/.xsession"
    chmod 0644 "${HOME}/.xsession"
  fi

  sudo systemctl enable xrdp >/dev/null
  sudo systemctl restart xrdp
'

user_name="$(orb run -m "${machine}" whoami | tr -d '\r\n')"
password_state="$(orb run -m "${machine}" bash -lc 'passwd -S "$(whoami)" 2>/dev/null | awk "{print \$2}"' | tr -d '\r\n' || true)"

echo
echo "XRDP is running."
echo "Open Microsoft Remote Desktop and connect to: localhost:3389"
echo "Username: ${user_name}"

if [ "${password_state}" = "NP" ] || [ -z "${password_state}" ]; then
  echo "No Linux password is set yet. Set one with:"
  echo "  orb run -m ${machine} bash -lc 'sudo passwd \"\$(whoami)\"'"
fi

echo
echo "Inside the RDP session, run:"
echo "  cd ${repo_root}/compositor"
echo "  cargo run"
