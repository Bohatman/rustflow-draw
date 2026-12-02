#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET="${1:-all}"

cd "${ROOT_DIR}"

if [[ ! -d "${ROOT_DIR}/vendor" ]]; then
  echo "Error: vendor/ directory not found. Run 'cargo vendor --locked vendor' on an online machine first."
  exit 1
fi

build_desktop() {
  echo "==> Building desktop app (offline, locked)..."
  cargo build --release --offline --locked -p rustflow-desktop -p rustflow-studio
}

build_server() {
  echo "==> Building web server (offline, locked)..."
  cargo build --release --offline --locked -p rustflow-server
}

build_web() {
  echo "==> Building WASM web bundle (offline, locked)..."
  if ! command -v trunk >/dev/null 2>&1; then
    echo "Error: 'trunk' is not installed in PATH."
    exit 1
  fi
  # Append cached trunk wasm-bindgen binary to PATH if present so --offline finds it
  for d in "${HOME}/.cache/trunk"/wasm-bindgen-*; do
    if [[ -x "${d}/wasm-bindgen" ]]; then
      export PATH="${PATH}:${d}"
    fi
  done
  if ! command -v wasm-bindgen >/dev/null 2>&1; then
    echo "Error: 'wasm-bindgen' (v0.2.130) not found in PATH or ~/.cache/trunk/."
    echo "Pre-install it in your airgap image (e.g. copy ~/.cache/trunk/wasm-bindgen-0.2.130/wasm-bindgen to /usr/local/bin/)."
    exit 1
  fi
  (cd "${ROOT_DIR}/apps/studio" && trunk build --release --offline)
}

case "${TARGET}" in
  desktop) build_desktop ;;
  server)  build_server ;;
  web)     build_web ;;
  all)
    build_desktop
    build_server
    build_web
    ;;
  *)
    echo "Usage: $0 [all|desktop|server|web]"
    exit 1
    ;;
esac

echo "==> Airgap build (${TARGET}) completed successfully."
