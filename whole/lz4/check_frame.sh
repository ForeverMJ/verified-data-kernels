#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd); base=$(dirname "$3")
exec bwrap --unshare-all --die-with-parent --new-session --clearenv --ro-bind /usr /usr \
  --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 --dir /etc \
  --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache --proc /proc --dev /dev --tmpfs /tmp \
  --ro-bind "$RUST_TOOLCHAIN" /rust --ro-bind "$base/original" /orig --ro-bind "$3" /reference.so --ro-bind "$here" /checker \
  --ro-bind "$2" /candidate.rs --setenv PATH /rust/bin:/usr/bin --setenv HOME /tmp --chdir /tmp \
  /bin/bash -ec 'rustc --edition=2021 -O --crate-type=cdylib /candidate.rs -o /tmp/block.so
    nm -D --defined-only --format=posix block.so > symbols
    python3 -c "expected=set(open(\"/checker/frame-symbols.txt\").read().split()); missing=expected-{l.split()[0] for l in open(\"symbols\") if l.split()[1]==\"T\"}; assert not missing, sorted(missing)"
    for name in lz4 lz4hc xxhash; do gcc -O2 -fPIC -c /orig/lib/$name.c -o $name.o; done
    for lib in /reference.so /tmp/block.so; do
        gcc -O2 -I/orig/lib /checker/frames.c "$lib" lz4.o lz4hc.o xxhash.o -Wl,-E -o blocks
        ./blocks > "$(basename "$lib").out"
    done
    cmp reference.so.out block.so.out
    printf "{\"frameSymbols\":46,\"comparedBytes\":%s}\n" "$(wc -c <reference.so.out)"'
