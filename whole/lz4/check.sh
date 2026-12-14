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
    python3 -c "expected=set(open(\"/checker/block-symbols.txt\").read().split()); missing=expected-{l.split()[0] for l in open(\"symbols\") if l.split()[1]==\"T\"}; assert not missing, sorted(missing)"
    for lib in /reference.so /tmp/block.so; do
        gcc -O2 -I/orig/lib /checker/blocks.c "$lib" -o blocks
        ./blocks > "$(basename "$lib").out"
    done
    cmp reference.so.out block.so.out
    gcc -O2 -I/orig/lib -I/orig/tests/tools -I/orig/programs /orig/tests/unit/unittest.c /orig/tests/unit/unittest_lz4.c /orig/tests/tools/datagen.c /orig/programs/timefn.c /tmp/block.so /reference.so -o unit
    ./unit -s1 > unit.log || { tail -80 unit.log >&2; exit 1; }
    tests=$(sed -n "s/.*] \([0-9]*\) tests, 0 failed.*/\1/p" unit.log)
    test "$tests" -gt 0
    printf "{\"blockSymbols\":50,\"upstreamBlockTests\":%s,\"comparedBytes\":%s}\n" "$tests" "$(wc -c <reference.so.out)"'
