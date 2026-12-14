#!/bin/bash
set -eu
engine=$1
baseline=$2
prefix=$3
lanes=$4
runner=$(cd "$(dirname "$0")/.." && pwd)/run.ts
mapfile -t parts < <(python3 -c 'import json,sys;print(*sorted(json.load(open(sys.argv[1]))),sep="\n")' "$baseline/zstd/encoder-slices/groups.json")
pids=()
for ((lane=0;lane<lanes;lane++)); do
    (
        for ((i=lane;i<${#parts[@]};i+=lanes)); do
            part=${parts[i]}
            job="$prefix-$part"
            if [[ -f "$job/zstd/result.json" ]]; then continue; fi
            bun "$runner" "$engine" "$baseline" "$job" "zstd-$part" zstd
        done
    ) &
    pids+=("$!")
done
status=0
for pid in "${pids[@]}"; do wait "$pid" || status=1; done
exit "$status"
