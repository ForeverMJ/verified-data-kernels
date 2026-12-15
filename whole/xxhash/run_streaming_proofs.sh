#!/usr/bin/env bash
# Run the release streaming checks in one user service. A second invocation
# cannot start while the fixed unit is active.
set -euo pipefail
script=$(realpath "$0")
runtime=$(realpath "${1:?usage: run_streaming_proofs.sh RUNTIME_DIRECTORY}")
output="$runtime/capped-proofs"
unit=verified-data-kernels-proof
if [[ ${2:-} != --inside ]]; then
    mkdir -p "$output"
    exec systemd-run --user --collect --unit="$unit" \
        -p MemoryMax=2G -p MemoryHigh=1536M -p MemorySwapMax=0 -p CPUQuota=100% \
        -p TasksMax=32 -p KillMode=control-group -p OOMPolicy=kill \
        -p NoNewPrivileges=yes -p RestrictAddressFamilies=AF_UNIX \
        -p ProtectSystem=strict -p "ReadWritePaths=$output" -p PrivateTmp=yes \
        /bin/bash "$script" "$runtime" --inside
fi

group=$(sed -n 's/^0:://p' /proc/self/cgroup)
group="/sys/fs/cgroup$group"
[[ $(basename "$group") == "$unit.service" ]]
[[ $(cat "$group/memory.max") == 2147483648 && $(cat "$group/memory.swap.max") == 0 ]]
[[ $(cat "$group/memory.high") == 1610612736 && $(cat "$group/pids.max") == 32 ]]
[[ $(cat "$group/cpu.max") == '100000 100000' ]]
unset PYTHONOPTIMIZE
export PYTHONDONTWRITEBYTECODE=1
export PYTHONPATH="$runtime/tools/angr-compat:$runtime/tools/symbolic"
base="$runtime/baselines/xxhash/original.so"
release="$runtime/packaged/release/libxxhash.so"
work=$(mktemp -d "$output/run-XXXXXXXX")
echo "Proof reports and logs: $work"
run() {
    local label=$1 checker=$2
    shift 2
    echo "Starting $label"
    /usr/bin/python3 "$(dirname "$script")/$checker.py" "$base" "$release" \
        "$work/$label.partial" --jobs 1 "$@" >"$work/$label.log" 2>&1
    mv "$work/$label.partial" "$work/$label.json"
    echo "Passed $label; service peak bytes $(cat "$group/memory.peak")"
}
run default-update prove_default_update3
run bounded-update prove_transition3 --checkpoint-dir "$output/cases"
run direct-update prove_direct_update3 --checkpoint-dir "$output/cases"
run default-short prove_seeded_digest3 --default-secret
run inline-short prove_seeded_digest3
run external-short prove_short_digest3
run default-long prove_long_digest3 --default-secret
run inline-long prove_long_digest3
run variable-long prove_variable_digest3
