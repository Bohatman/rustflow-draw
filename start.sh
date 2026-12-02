#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ -f "${ROOT_DIR}/.env" ]]; then
  while IFS= read -r line || [[ -n "${line}" ]]; do
    line="${line%$'\r'}"
    [[ -z "${line}" || "${line}" =~ ^[[:space:]]*# ]] && continue
    if [[ "${line}" =~ ^[A-Za-z_][A-Za-z0-9_]*= ]]; then
      key="${line%%=*}"
      val="${line#*=}"
      if [[ "${val}" =~ ^\"(.*)\"$ ]]; then
        val="${BASH_REMATCH[1]}"
      elif [[ "${val}" =~ ^\'(.*)\'$ ]]; then
        val="${BASH_REMATCH[1]}"
      fi
      export "${key}=${val}"
    fi
  done < "${ROOT_DIR}/.env"
fi

export PORT="${PORT:-6129}"
export BOHAT_STATIC_DIR="${BOHAT_STATIC_DIR:-${ROOT_DIR}/apps/studio/dist}"

BIN="${ROOT_DIR}/target/release/bohat-draw"
if [[ ! -x "${BIN}" ]]; then
  echo "Building 100% Rust release binary..." >&2
  cargo build --release --offline --locked -p rustflow-studio --manifest-path "${ROOT_DIR}/Cargo.toml"
fi

ulimit -n 65536 2>/dev/null || true
exec "${BIN}" --server
