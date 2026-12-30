#!/bin/sh
# Builds this checkout's `wf-lazy`, the launcher everything else is started with, so it cannot itself go through `wf run`.
set -eu
cd "$(dirname "$0")/../.."
target="${CARGO_TARGET_DIR:-clis/target}"
bootstrap="$target/.wf-compile-bootstrap"
set -- cargo build -q --locked --manifest-path clis/Cargo.toml --target-dir "$target" -p wf-lazy
[ ! -e "$bootstrap" ] || exec "$bootstrap" cache compiler -- "$@"
exec "$@"
