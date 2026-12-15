#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd); runtime=$(realpath "$2"); base="$runtime/baselines/xxhash"
artifact=()
if [[ $# -eq 3 ]]; then
  artifact=(--ro-bind "$(realpath "$3")" /release.so)
fi
exec bwrap --unshare-all --die-with-parent --new-session --clearenv --ro-bind /usr /usr \
  --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache \
  --proc /proc --dev /dev --tmpfs /tmp --ro-bind "$runtime/tools/rust" /rust \
  --ro-bind "$runtime/baselines/lz4" /lz4 --ro-bind "$base/original" /upstream \
  --ro-bind "$base/baseline.json" /contract.json --ro-bind "$base/original.so" /reference.so \
  --ro-bind "$here" /checker --ro-bind "$(realpath "$1")" /candidate.rs \
  "${artifact[@]}" --setenv LD_LIBRARY_PATH /tmp --setenv HOME /tmp --setenv PATH /rust/bin:/usr/bin --chdir /tmp /bin/bash -ec '
    if test -f /release.so; then
      cp /release.so /tmp/libxxhash.so
    else
      rustc -O --edition=2021 --crate-type=cdylib /candidate.rs -o /tmp/libxxhash.so
    fi
    ln -s libxxhash.so libxxhash.so.0
    python3 /checker/replay/check_shared_secret.py /reference.so /tmp/libxxhash.so shared-secret.json
    python3 /checker/replay/check_state_input.py /reference.so /tmp/libxxhash.so
    python3 /checker/replay/check_state_input_matrix.py /reference.so /tmp/libxxhash.so > state-input.json || { cat state-input.json >&2; exit 1; }
    python3 /checker/check.py > suite.json
    gcc -O2 -I/upstream /checker/state_exchange.c -ldl -o exchange
    ./exchange /reference.so /tmp/libxxhash.so > exchange-count
    python3 /checker/downstream.py /lz4 /tmp/libxxhash.so downstream.json
    python3 -c "import json; print(json.dumps(dict(sharedSecret=json.load(open(\"shared-secret.json\")),stateInput=json.load(open(\"state-input.json\")),suite=json.load(open(\"suite.json\")),mixedStateCases=int(open(\"exchange-count\").read()),downstream=json.load(open(\"downstream.json\"))),indent=2))"'
