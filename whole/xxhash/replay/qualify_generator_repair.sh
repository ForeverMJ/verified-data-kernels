#!/usr/bin/env bash
# Rebuild a merged Boulder candidate as the packaged cdylib and test that exact file.
set -euo pipefail
here=$(dirname "$(realpath "$0")")
whole=$(realpath "$here/../..")
runtime=$(realpath "${1:?runtime directory required}")
job=$(realpath "${2:?Boulder xxhash job directory required}")
out=$(realpath "${3:?existing output directory required}")
package="$whole/results/libraries/xxhash"
base="$runtime/baselines/xxhash"
miri="$runtime/tools/miri-20250918"
git -C "$job/product" show main:lib.rs > "$out/candidate.rs"
python3 - "$whole" "$job" "$out/candidate.rs" <<'PY'
from pathlib import Path
import hashlib, sys
whole, job, source = map(Path, sys.argv[1:])
sys.path.insert(0, str(whole))
from ledger import check_generation, load
result = load(job / "result.json")
assert result["pin"] == load(whole / "inventory/xxhash.json")["pin"] and result["familyAccepted"]
digest = hashlib.sha256(source.read_bytes()).hexdigest()
receipt, = [p for p in job.glob("round-*/receipt.json") if load(p)["sourceSha256"] == digest and load(p)["gate"] == "merged"]
check_generation(receipt, digest)
PY
sandbox=(bwrap --unshare-all --die-with-parent --new-session --clearenv --ro-bind /usr /usr
    --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64
    --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache
    --proc /proc --dev /dev --tmpfs /tmp --setenv HOME /tmp --chdir /tmp)
"${sandbox[@]}" --ro-bind "$runtime/tools/rust" /rust --ro-bind "$package" /pkg \
    --ro-bind "$out/candidate.rs" /pkg/src/lib.rs --setenv PATH /rust/bin:/usr/bin \
    /bin/bash -ec 'cd /pkg && cargo build --offline --locked --release -j1 --target-dir /tmp/target >&2
        cat /tmp/target/release/libxxhash.so' > "$out/libxxhash.so"
mkdir -p "$out/miri"
"${sandbox[@]}" --ro-bind "$miri/toolchain" /miri --ro-bind "$miri/sysroot" /sysroot \
    --ro-bind "$here" /checker --bind "$out/miri" /results --ro-bind "$out/candidate.rs" /candidate.rs \
    --setenv PATH /miri/bin:/usr/bin --setenv MIRI /miri/bin/miri --setenv MIRI_SYSROOT /sysroot \
    --setenv RUSTC /miri/bin/rustc --setenv CARGO_BUILD_JOBS 1 \
    /bin/bash -ec 'python3 /checker/record_generator_miri.py /results --candidate /candidate.rs
        python3 /checker/record_generator_miri.py /results/state-input --candidate /candidate.rs --state-input'
bash "$here/../qualify.sh" "$out/candidate.rs" "$runtime" "$out/libxxhash.so" > "$out/native.json"
"${sandbox[@]}" --ro-bind "$here" /checker --ro-bind "$base/original.so" /original.so \
    --ro-bind "$out/libxxhash.so" /replacement.so --setenv PATH /usr/bin /bin/bash -ec \
    'python3 /checker/check_generate_secret_alias.py /original.so /replacement.so /tmp/report && cat /tmp/report' > "$out/overlap.json"
unset PYTHONOPTIMIZE
export PYTHONDONTWRITEBYTECODE=1 PYTHONPATH="$runtime/tools/angr-compat:$runtime/tools/symbolic"
python3 "$here/../prove_state_input.py" "$base/original.so" "$out/libxxhash.so" "$out/state-input-proof.json"
python3 "$here/../prove.py" "$base/original.so" "$out/libxxhash.so" "$out/release-proof.json"
python3 "$here/../prove_oneshot3_short.py" "$base/original.so" "$out/libxxhash.so" "$out/oneshot-short.json" --jobs 1 --native-report "$out/native.json" --checkpoint-dir "$out/short-checkpoints"
python3 - "$out" "$whole" <<'PY'
from pathlib import Path
import hashlib, json, sys

out, whole = map(Path, sys.argv[1:])
def load(path):
    return json.loads(path.read_text())
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

evidence = whole / "results/libraries/xxhash/evidence"
prior = load(evidence / "release-native.json")
native = load(out / "native.json")
overlap = load(out / "overlap.json")
miri = load(out / "miri/generator-miri.json")
binary = digest(out / "libxxhash.so")
state_proof = load(out / "state-input-proof.json")
assert state_proof["sha256"] == {"original": load(whole / "inventory/xxhash.json")["sha256"], "candidate": binary}
assert [(r["width"], r["buffered"], r["offset"], r["length"], r["differentReturnOrState"])
        for r in state_proof["cases"]] == [
            (32, 15, 38, 3, "unsat"), (32, 1, 10, 31, "unsat"),
            (64, 31, 70, 3, "unsat"), (64, 1, 10, 63, "unsat")]
short = load(out / "oneshot-short.json")
assert short["sha256"] == {"c": load(whole / "inventory/xxhash.json")["sha256"], "rust": binary}
proof = load(out / "release-proof.json")
prior_proof = load(evidence / "cargo-release-proof.json")
assert proof["originalSha256"] == prior_proof["originalSha256"] and proof["candidateSha256"] == binary
assert proof["functions"].keys() == prior_proof["functions"].keys()
assert native["downstream"]["replacementSha256"] == overlap["images"]["rust"] == binary
assert overlap["images"]["c"] == load(whole / "inventory/xxhash.json")["sha256"]
assert miri["sourceSha256"] == digest(out / "candidate.rs")
assert miri["harnessSha256"] == digest(whole / "xxhash/replay/generator_alias_miri.rs")
assert set(miri["modes"]) == {"stacked", "tree"}
assert all(v["status"] == "passed" and v["exitCode"] == 0 and v["logSha256"] ==
           digest(out / "miri" / (k + ".log")) for k, v in miri["modes"].items())
state_dir = out / "miri/state-input"
state_miri = load(state_dir / "state-input-miri.json")
assert state_miri["sourceSha256"] == miri["sourceSha256"]
assert state_miri["harnessSha256"] == digest(whole / "xxhash/replay/state_input_miri.rs")
assert set(state_miri["modes"]) == {"stacked", "tree"}
assert all(v["status"] == "passed" and v["exitCode"] == 0 and
           v["logSha256"] == digest(state_dir / (k + ".log")) for k,v in state_miri["modes"].items())
assert native["suite"] == prior["suite"] and native["mixedStateCases"] == prior["mixedStateCases"]
assert native["downstream"]["cases"] == prior["downstream"]["cases"]
shared = native["sharedSecret"]
assert shared["sha256"] == {"c": overlap["images"]["c"], "rust": binary}
assert shared["results"] == load(evidence / "repaired-shared-secret.json")["results"]
matrix = native["stateInput"]
assert matrix["sha256"] == {"original": overlap["images"]["c"], "candidate": binary}
assert [(r["width"], r["cases"], r["mismatches"]) for r in matrix["cases"]] == [(32,7833,0), (64,50535,0)]
previous_overlap = load(evidence / "release-generator-overlap.json")
assert all(overlap[k] == previous_overlap[k] for k in ("cases", "outputSha256", "distinguishHashOrdering"))
print(json.dumps(dict(sourceSha256=miri["sourceSha256"], candidateSha256=binary,
                      sameAsPriorRelease=binary == prior["downstream"]["replacementSha256"],
                      shortOneshotCases=len(short["cases"]), mixedStateCases=native["mixedStateCases"], overlapCases=overlap["cases"])))
PY
