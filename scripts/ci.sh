#!/usr/bin/env bash
# The whole gate, the same locally and in CI. Run it before you hand work off.
set -euo pipefail
cd "$(dirname "$0")/.."
step() { printf '\n== %s\n' "$*"; "$@"; }
check_features() {
    step cargo clippy --workspace --all-targets --locked "$@" -- -D warnings
    step cargo test --workspace --locked "$@"
    RUSTDOCFLAGS="-D warnings" step cargo doc --workspace --no-deps --locked "$@"
}

step cargo fmt --all -- --check
# Add a call for each supported feature combination as the workspace grows.
check_features
printf '\nci: all checks passed\n'
