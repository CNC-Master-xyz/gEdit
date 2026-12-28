#!/bin/sh
# The Rust unit tests of harness.rs, in the patched app that sync.sh built (run sync.sh first).
# Usage: tests/runtime/rust-tests.sh   (see tests/runtime/README.md)
exec node "$(dirname "$0")/harness/rust-tests.mjs" "$@"
