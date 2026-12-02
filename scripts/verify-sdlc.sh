#!/usr/bin/env bash
set -euo pipefail

echo "==> [1/3] Checking Rust formatting (cargo fmt --check)..."
cargo fmt --all -- --check

echo "==> [2/3] Running strict Clippy lints (cargo clippy -- -D warnings)..."
cargo clippy --workspace --all-targets --offline --locked -- -D warnings

echo "==> [3/3] Running Workspace Unit, VRT & Benchmark Tests..."
cargo test --workspace --offline --locked

echo "==> All SDLC quality gates passed!"
