#!/usr/bin/env bash
set -euo pipefail

WT_ROOT="/home/bohat/projects/rustflow-draw/.worktrees/zero-deps"

if [ -f /home/bohat/projects/rustflow-draw/.env ]; then
  set -a
  source /home/bohat/projects/rustflow-draw/.env
  set +a
fi

export PORT="${BOHAT_STD_PORT:-6130}"
export BOHAT_STATIC_DIR="${BOHAT_STATIC_DIR:-$WT_ROOT/apps/studio/dist}"
export BOHAT_SESSION_FILE="${BOHAT_SESSION_FILE:-$WT_ROOT/data/sessions.json}"

BIN="$WT_ROOT/target/release/bohat-draw"
if [ ! -x "$BIN" ]; then
  echo "Building 100% Built-In Rust (Zero-Deps) release binary..." >&2
  cargo build --release -p rustflow-studio --bin bohat-draw --manifest-path "$WT_ROOT/Cargo.toml"
fi

exec "$BIN" --server
