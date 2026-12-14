#!/bin/bash
set -eu
engine=$1
baselines=$2
jobs=$3
shift 3
runner=$(cd "$(dirname "$0")/.." && pwd)/run.ts
for group in "$@"; do
    case "$group" in entropy|hufwrite|hufread|thread|hash|fast|lazy|opt|ldm|blocks|mt|encode|decode|decodeblock|dictsort|dicttrain) ;; *) exit 2 ;; esac
    bun "$runner" "$engine" "$baselines" "$jobs-$group" "zstd-$group"
done
