#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd); base=$(dirname "$3")
if [[ -n ${XXHASH_MIRI_ROOT:-} ]]; then
  bwrap --die-with-parent --unshare-all --new-session --clearenv --ro-bind /usr /usr \
    --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
    --proc /proc --dev /dev --tmpfs /tmp --ro-bind "$XXHASH_MIRI_ROOT/toolchain" /miri \
    --ro-bind "$XXHASH_MIRI_ROOT/sysroot" /sysroot --ro-bind "$here/replay" /checker \
    --ro-bind "$2" /candidate.rs --setenv PATH /miri/bin:/usr/bin --setenv HOME /tmp \
    --setenv CARGO_HOME /tmp/cargo --setenv MIRI /miri/bin/miri --setenv RUSTC /miri/bin/rustc \
    --setenv MIRI_SYSROOT /sysroot --setenv CARGO_BUILD_JOBS 1 --chdir /tmp \
    /bin/bash -ec 'if ! python3 /checker/record_generator_miri.py /tmp/results --candidate /candidate.rs; then
      cat /tmp/results/stacked.log /tmp/results/tree.log >&2
      echo "XXH3_generateSecret overlap contract: the destination is seed[136..272] of a 288-byte allocation. Copy the disjoint prefix first, then hash all 288 post-copy bytes. Keep shared Rust references disjoint from writes for their full lifetime." >&2
      exit 1
    fi
    if ! python3 /checker/record_generator_miri.py /tmp/state-input --candidate /candidate.rs --state-input; then
      cat /tmp/state-input/stacked.log /tmp/state-input/tree.log >&2
      echo "XXH32_update/XXH64_update: The input may point inside the state. For the 3-byte state-backed input, fill the stripe, consume it, clear bufferedSize, then copy the tail from the live caller bytes. Preserve Rust aliasing rules for both update paths. The C memcpy ranges are disjoint." >&2
      exit 1
    fi'
fi
exec bwrap --die-with-parent --unshare-all --new-session --clearenv --ro-bind /usr /usr \
  --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache \
  --proc /proc --dev /dev --tmpfs /tmp --ro-bind "$RUST_TOOLCHAIN" /rust --ro-bind "$base/original" /upstream \
  --ro-bind "$3" /reference.so --ro-bind "$2" /candidate.rs --ro-bind "$here" /checker \
  --ro-bind "$base/baseline.json" /contract.json --setenv PATH /rust/bin:/usr/bin --setenv HOME /tmp --chdir /tmp \
  /bin/bash -ec 'rustc --edition=2021 -O --crate-type=cdylib /candidate.rs -o libxxhash.so
    python3 /checker/replay/check_shared_secret.py /reference.so /tmp/libxxhash.so shared-secret.json
    python3 /checker/replay/check_state_input.py /reference.so /tmp/libxxhash.so
    python3 /checker/replay/check_state_input_matrix.py /reference.so /tmp/libxxhash.so > state-input.json || { cat state-input.json >&2; exit 1; }
    python3 /checker/check.py'
