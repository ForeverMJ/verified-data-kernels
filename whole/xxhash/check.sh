#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd); base=$(dirname "$3")
exec bwrap --die-with-parent --unshare-all --new-session --clearenv --ro-bind /usr /usr \
  --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache \
  --proc /proc --dev /dev --tmpfs /tmp --ro-bind "$RUST_TOOLCHAIN" /rust --ro-bind "$base/original" /upstream \
  --ro-bind "$3" /reference.so --ro-bind "$2" /candidate.rs --ro-bind "$here" /checker \
  --ro-bind "$base/baseline.json" /contract.json --setenv PATH /rust/bin:/usr/bin --setenv HOME /tmp --chdir /tmp \
  /bin/bash -ec 'rustc --edition=2021 -O --crate-type=cdylib /candidate.rs -o libxxhash.so
    python3 /checker/check.py'
