#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo run --release -p fasti-bench -- --iterations "${1:-200000}"
