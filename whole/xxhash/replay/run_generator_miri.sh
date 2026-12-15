#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/src"
cp "${2:-$here/generator_alias_miri.rs}" "$work/src/main.rs"
cp -- "${1:-$here/../../results/libraries/xxhash/src/lib.rs}" "$work/src/provider.rs"
cat > "$work/Cargo.toml" <<'TOML'
[package]
name = "xxhash-generator-alias-check"
version = "0.1.0"
edition = "2021"
TOML
cd "$work"
cargo miri run
