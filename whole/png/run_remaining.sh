#!/bin/bash
set -eu
engine=$1
baselines=$2
jobs=$3
shift 3
runner=$(cd "$(dirname "$0")/.." && pwd)/run.ts
for group in "$@"; do
    case "$group" in io|transforms|readtrans|readutil|reader|writer|core|writeutil) ;; *) exit 2 ;; esac
    bun "$runner" "$engine" "$baselines" "$jobs-$group" "png-$group"
done
