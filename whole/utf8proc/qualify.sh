#!/bin/bash
# Usage: bash qualify.sh SOURCE_RS RUNTIME_ROOT
set -eu
here=$(cd "$(dirname "$0")" && pwd)
runtime=$(realpath "$2"); base="$runtime/baselines/utf8proc"
test "$(git -C "$runtime/netcdf" rev-parse HEAD)" = 3a6b1debf1557f07b606ce3653e44f0d711203be
exec bwrap --die-with-parent --unshare-all --new-session --clearenv \
  --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache \
  --proc /proc --dev /dev --tmpfs /tmp --ro-bind "$runtime/tools/rust" /rust \
  --ro-bind "$here" /checker --ro-bind "$base/original" /original \
  --ro-bind "$base/original.so" /reference.so --ro-bind "$(realpath "$1")" /candidate/lib.rs \
  --ro-bind "$here/../inventory/utf8proc.json" /inventory.json \
  --ro-bind "$runtime/unicode-conformance" /unicode --ro-bind "$runtime/netcdf" /netcdf \
  --ro-bind "$runtime/netcdf-build" /netcdf-build \
  --setenv PATH /rust/bin:/usr/bin --setenv HOME /tmp --setenv PYTHONDONTWRITEBYTECODE 1 --chdir /tmp \
  /bin/bash -ec '
    gcc -std=c11 -I/original /checker/tables.c -o export-tables
    ./export-tables > tables.rs
    cp /candidate/lib.rs lib.rs
    rustc --edition=2021 -A warnings -O --crate-type=cdylib lib.rs -o libutf8proc.so
    python3 /checker/gate.py
    python3 /checker/conformance.py /original /unicode /tmp/libutf8proc.so
    cc -O2 -std=gnu11 -I/original /checker/scalars.c -ldl -o compare
    ./compare /reference.so /tmp/libutf8proc.so
    cc -O2 -std=gnu11 -I/original /checker/map_options.c -ldl -o compare_options
    ./compare_options /reference.so /tmp/libutf8proc.so
    cc -O2 -std=gnu11 -I/original /checker/decompose_callbacks.c -ldl -o compare_callbacks
    ./compare_callbacks /reference.so /tmp/libutf8proc.so
    cc -O2 -std=gnu11 -I/original /checker/decomposition_buffers.c -ldl -o compare_buffers
    ./compare_buffers /reference.so /tmp/libutf8proc.so
    cc -O2 -std=gnu11 -I/original /checker/map_alloc.c -ldl -o compare_alloc
    ./compare_alloc /reference.so > reference-alloc.txt
    ./compare_alloc /tmp/libutf8proc.so > rust-alloc.txt
    cmp reference-alloc.txt rust-alloc.txt
    cc -O2 -std=gnu11 -I/original /checker/reencode_buffers.c -ldl -o compare_reencode
    ./compare_reencode /reference.so
    ./compare_reencode /tmp/libutf8proc.so
    cc -O2 -std=gnu11 -I/original /checker/control_sequences.c -ldl -o compare_controls
    ./compare_controls /reference.so
    ./compare_controls /tmp/libutf8proc.so
    bash /checker/downstream.sh /netcdf /netcdf-build /tmp/libutf8proc.so /tmp/out'
