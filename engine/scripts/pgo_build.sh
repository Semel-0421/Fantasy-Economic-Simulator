#!/usr/bin/env bash
# Profile-guided release build of the speed-measurement harness (fes-refactor-baseline).
# Usage: bash engine/scripts/pgo_build.sh [WEEKS=26]
# Env:   TOOLCHAIN (default +1.99.1, "" = repo default), PGO_DIR (default <repo>/target-pgo).
# Output: $PGO_DIR/use/release/fes-refactor-baseline[.exe]; the normal release stays untouched.
# Only rustc flags -Cprofile-generate / -Cprofile-use; no target-cpu, allocator or panic change.
set -euo pipefail

WEEKS="${1:-26}"
TC="${TOOLCHAIN-+1.99.1}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
H="$ROOT/Docs/superpowers/research/2026-12-16-refactor-baseline"
PGO_DIR="${PGO_DIR:-$ROOT/target-pgo}"
# rustc on Windows wants drive-style paths, not /d/...
win() { if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else echo "$1"; fi; }

SYSROOT="$(rustc ${TC:+$TC} --print sysroot)"
HOST="$(rustc ${TC:+$TC} -vV | sed -n 's/^host: //p')"
PROFDATA="$SYSROOT/lib/rustlib/$HOST/bin/llvm-profdata"
[ -x "$PROFDATA" ] || PROFDATA="$PROFDATA.exe"
if [ ! -x "$PROFDATA" ]; then
  echo "llvm-profdata not found. Run: rustup component add llvm-tools-preview ${TC:+--toolchain ${TC#+}}" >&2
  exit 1
fi

RAW="$PGO_DIR/raw"; MERGED="$PGO_DIR/merged.profdata"
rm -rf "$RAW" "$MERGED"; mkdir -p "$RAW"
cd "$H"

echo "== 1/3 instrumented build =="
RUSTFLAGS="-Cprofile-generate=$(win "$RAW")" CARGO_TARGET_DIR="$(win "$PGO_DIR/gen")" \
  cargo ${TC:+$TC} build --locked --release

echo "== 2/3 training run: fullscale, seed 1, $WEEKS weeks =="
"$PGO_DIR/gen/release/fes-refactor-baseline" ../../../../data --dataset fullscale --seed 1 \
  --weeks "$WEEKS" --pass normal > "$PGO_DIR/training.csv"
"$PROFDATA" merge -o "$(win "$MERGED")" "$(win "$RAW")"

echo "== 3/3 optimised build =="
RUSTFLAGS="-Cprofile-use=$(win "$MERGED") -Cllvm-args=-pgo-warn-missing-function" \
  CARGO_TARGET_DIR="$(win "$PGO_DIR/use")" cargo ${TC:+$TC} build --locked --release
echo "PGO binary: $PGO_DIR/use/release/fes-refactor-baseline"
