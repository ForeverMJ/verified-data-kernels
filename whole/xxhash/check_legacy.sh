#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd); base=$(dirname "$3")
exec bwrap --unshare-all --die-with-parent --new-session --clearenv --ro-bind /usr /usr \
  --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache \
  --proc /proc --dev /dev --tmpfs /tmp --ro-bind "$RUST_TOOLCHAIN" /rust --ro-bind "$base/original" /original \
  --ro-bind "$3" /reference.so --ro-bind "$2" /port.rs --ro-bind "$here" /checker \
  --setenv PATH /rust/bin:/usr/bin --setenv HOME /tmp --chdir /tmp /bin/bash -ec '
    rustc --edition 2021 -O --crate-type cdylib /port.rs -o libxxhash.so
    for provider in /reference.so /tmp/libxxhash.so; do
      gcc -O2 -I/original /checker/legacy.c "$provider" -o exercise
      ./exercise > "$(basename "$provider").out"
    done
    cmp reference.so.out libxxhash.so.out
    test -s reference.so.out
    printf "{\"legacyOutputBytes\":%s}\n" "$(wc -c <reference.so.out)"'
