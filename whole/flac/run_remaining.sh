#!/bin/bash
# Dispatch distinct FLAC module groups using one bounded worker slot.
set -eu
engine=$1
baselines=$2
jobs=$3
shift 3
runner=$(cd "$(dirname "$0")/.." && pwd)/run.ts
for group in "$@"; do
    case "$group" in support|framing|lpc|simd) ;; *) exit 2 ;; esac
    bun "$runner" "$engine" "$baselines" "$jobs-$group" "flac-$group"
done
