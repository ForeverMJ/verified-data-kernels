#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd); base=$(dirname "$3")
exec bwrap --unshare-all --die-with-parent --new-session --clearenv --ro-bind /usr /usr \
  --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 --dir /etc \
  --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache --proc /proc --dev /dev --tmpfs /tmp \
  --ro-bind "$RUST_TOOLCHAIN" /rust --ro-bind "$base/original" /orig --ro-bind "$3" /reference.so --ro-bind "$here" /checker \
  --ro-bind "$2" /candidate.rs --setenv PATH /rust/bin:/usr/bin --setenv HOME /tmp --chdir /tmp \
  /bin/bash -ec 'rustc --edition=2021 -O --crate-type=cdylib /candidate.rs -o /tmp/block.so
    objdump -d /tmp/block.so > instructions
    grep -Eq "^[[:space:]]*[[:xdigit:]]+:.*[[:space:]]v?pclmul[a-z0-9]*[[:space:]]" instructions
    gcc -O2 -I/orig /checker/crc_flags.c /tmp/block.so -o flags
    ./flags
    python3 /checker/crc.py /reference.so /tmp/block.so'
