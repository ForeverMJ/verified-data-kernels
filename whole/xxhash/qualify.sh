#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd); runtime=$(realpath "$2"); base="$runtime/baselines/xxhash"
exec bwrap --unshare-all --die-with-parent --new-session --clearenv --ro-bind /usr /usr \
  --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache \
  --proc /proc --dev /dev --tmpfs /tmp --ro-bind "$runtime/tools/rust" /rust \
  --ro-bind "$runtime/baselines/lz4" /lz4 --ro-bind "$base/original" /upstream \
  --ro-bind "$base/baseline.json" /contract.json --ro-bind "$base/original.so" /reference.so \
  --ro-bind "$here" /checker --ro-bind "$(realpath "$1")" /candidate.rs \
  --setenv HOME /tmp --setenv PATH /rust/bin:/usr/bin --chdir /tmp /bin/bash -ec '
    rustc -O --edition=2021 --crate-type=cdylib /candidate.rs -o /tmp/libxxhash.so
    python3 /checker/check.py > suite.json
    gcc -O2 -I/upstream /checker/state_exchange.c -ldl -o exchange
    ./exchange /reference.so /tmp/libxxhash.so > exchange-count
    python3 /checker/downstream.py /lz4 /tmp/libxxhash.so downstream.json
    python3 -c "import json; print(json.dumps(dict(suite=json.load(open(\"suite.json\")),mixedStateCases=int(open(\"exchange-count\").read()),downstream=json.load(open(\"downstream.json\"))),indent=2))"'
