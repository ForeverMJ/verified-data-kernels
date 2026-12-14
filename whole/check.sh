#!/bin/bash
set -eu
dir=$(cd "$(dirname "$0")" && pwd)
exec bwrap --die-with-parent --unshare-all --new-session --clearenv \
  --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache \
  --proc /proc --dev /dev --tmpfs /tmp --ro-bind "$RUST_TOOLCHAIN" /rust \
  --ro-bind "$dir" /checker --ro-bind "$2" /input.rs --ro-bind "$3" /original.so \
  --setenv PATH /rust/bin:/usr/bin --setenv HOME /tmp --chdir /tmp \
  /bin/bash -ec 'rustc --edition 2021 -O --crate-type cdylib /input.rs -o candidate.so
    python3 /checker/compare.py "$1" /original.so /tmp/candidate.so' bash "$1"
