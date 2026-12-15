#!/usr/bin/env bash
# Build once, then use the same shared object for both downstream and proof checks.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
runtime=$(realpath "${1:?runtime directory required}")
job=$(realpath "${2:?Boulder job directory required}")
out=$(realpath "${3:?existing output directory required}")
git -C "$job/product" show main:lib.rs > "$out/candidate.rs"
python3 - "$job" "$out/candidate.rs" <<'PY'
import hashlib, json, sys
from pathlib import Path
job,source=map(Path,sys.argv[1:])
result=json.loads((job/"result.json").read_text())
assert result["familyAccepted"] and result["pin"]=="dfbebc36e7a17a0f9511798c1bd77d96f0e74413"
digest=hashlib.sha256(source.read_bytes()).hexdigest()
receipts=[json.loads(p.read_text()) for p in job.glob("round-*/receipt.json")]
assert any(r["gate"]=="merged" and r["sourceSha256"]==digest and
           r["counts"]["fourccBytePairs"]==262144 for r in receipts)
PY
sandbox=(bwrap --unshare-all --die-with-parent --new-session --clearenv --ro-bind /usr /usr
    --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64
    --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache
    --proc /proc --dev /dev --tmpfs /tmp --setenv HOME /tmp --chdir /tmp)
"${sandbox[@]}" --ro-bind "$runtime/tools/rust" /rust --ro-bind "$out/candidate.rs" /candidate.rs \
    --setenv PATH /rust/bin:/usr/bin /bin/bash -ec '
        rustc -O --edition=2021 --crate-type=cdylib /candidate.rs -o libdrwav.so
        cat libdrwav.so' > "$out/libdrwav.so"
native=("${sandbox[@]}" --ro-bind "$runtime/baselines/alaw" /base --ro-bind "$runtime/whisper-downstream" /whisper
    --ro-bind "$runtime/audio-dev/sysroot/usr/include" /audio-include --ro-bind "$here" /checker
    --ro-bind "$out/libdrwav.so" /replacement.so --setenv PATH /usr/bin)
"${native[@]}" /bin/bash -ec '
    for name in reference replacement; do
        provider=/base/original.so
        if test "$name" = replacement; then provider=/replacement.so; fi
        gcc -O2 -frounding-math -I/base/original /checker/wave_io.c "$provider" -lm -o client
        ./client --write-size-env > "$name.env"
        ./client > "$name.out" 2> "$name.count"
        grep -Fxq "metadataSizeCases=216" "$name.count"
        grep -Fxq "fourccBytePairs=262144" "$name.count"
    done
    diff -u reference.env replacement.env >&2
    cmp reference.out replacement.out
    cat reference.env' > "$out/write-size-env.txt"
"${native[@]}" /usr/bin/python3 /checker/upstream.py /base/original /replacement.so /whisper/samples/jfk.wav \
    -I /audio-include -I /audio-include/x86_64-linux-gnu > "$out/upstream.json"
"${native[@]}" /bin/bash -ec '
    python3 /checker/downstream.py /whisper /base /replacement.so /tmp/downstream.json
    cat /tmp/downstream.json' > "$out/downstream.json"
export PYTHONDONTWRITEBYTECODE=1
unset PYTHONOPTIMIZE
export PYTHONPATH="$runtime/tools/angr-compat:$runtime/tools/symbolic"
for checker in prove_w64_size check_write_sizes check_sample_codes prove_reader_code prove_state_accessors prove_queries prove_identifiers prove; do
    python3 "$here/$checker.py" "$runtime/baselines/alaw/original.so" "$out/libdrwav.so" "$out/$checker.json"
done
python3 "$here/record_release.py" "$job" "$runtime/baselines/alaw/original.so" "$out"
