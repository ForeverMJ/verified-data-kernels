#!/bin/bash
set -eu
dir=$(cd "$(dirname "$0")" && pwd)
work=$(dirname "$3")
exec bwrap --die-with-parent --unshare-all --new-session --clearenv \
  --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache \
  --proc /proc --dev /dev --tmpfs /tmp --ro-bind "$RUST_TOOLCHAIN" /rust \
  --ro-bind "$dir" /checker --ro-bind "$work/original" /original --ro-bind "$2" /candidate/lib.rs \
  --ro-bind "$dir/../inventory/utf8proc.json" /inventory.json \
  --setenv PATH /rust/bin:/usr/bin --setenv HOME /tmp --chdir /tmp /bin/bash -ec '
    gcc -std=c11 -I/original /checker/tables.c -o export-tables
    ./export-tables > tables.rs
    cp /candidate/lib.rs lib.rs
    rustc --edition=2021 -A warnings -O --crate-type=cdylib lib.rs -o libutf8proc.so
    python3 /checker/gate.py'
