#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "${script_dir}/.." && pwd)"

machine="${ORB_MACHINE:-devvm}"
display="${COMPOSITOR_DISPLAY:-host.orb.internal:0}"
winit_backend="${WINIT_UNIX_BACKEND:-x11}"
libgl_indirect="${LIBGL_ALWAYS_INDIRECT:-1}"
libgl_software="${LIBGL_ALWAYS_SOFTWARE:-1}"
libgl_dri3_disable="${LIBGL_DRI3_DISABLE:-1}"
mesa_loader_driver="${MESA_LOADER_DRIVER_OVERRIDE:-llvmpipe}"
gallium_driver="${GALLIUM_DRIVER:-llvmpipe}"

if ! command -v orb >/dev/null 2>&1; then
  echo "error: orb CLI is not installed or not in PATH" >&2
  exit 1
fi

echo "Starting compositor in OrbStack machine '${machine}'..."
echo "Using DISPLAY=${display} and WINIT_UNIX_BACKEND=${winit_backend}"
echo "Using LIBGL_ALWAYS_INDIRECT=${libgl_indirect}, LIBGL_ALWAYS_SOFTWARE=${libgl_software}, LIBGL_DRI3_DISABLE=${libgl_dri3_disable}"
echo "Using MESA_LOADER_DRIVER_OVERRIDE=${mesa_loader_driver}, GALLIUM_DRIVER=${gallium_driver}"

orb run -m "${machine}" bash -lc '
  cd "$1/compositor"
  display="$2"
  backend="$3"
  libgl_indirect="$4"
  libgl_software="$5"
  libgl_dri3_disable="$6"
  mesa_loader_driver="$7"
  gallium_driver="$8"
  shift 8
  DISPLAY="$display" \
  WINIT_UNIX_BACKEND="$backend" \
  LIBGL_ALWAYS_INDIRECT="$libgl_indirect" \
  LIBGL_ALWAYS_SOFTWARE="$libgl_software" \
  LIBGL_DRI3_DISABLE="$libgl_dri3_disable" \
  MESA_LOADER_DRIVER_OVERRIDE="$mesa_loader_driver" \
  GALLIUM_DRIVER="$gallium_driver" \
  cargo run -- "$@"
' _ "${repo_root}" "${display}" "${winit_backend}" "${libgl_indirect}" "${libgl_software}" "${libgl_dri3_disable}" "${mesa_loader_driver}" "${gallium_driver}" "$@"
