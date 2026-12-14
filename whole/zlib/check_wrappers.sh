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
    python3 -c "expected=set(open(\"/checker/wrapper-symbols.txt\").read().split()); missing=expected-{l.split()[0] for l in open(\"symbols\") if l.split()[1]==\"T\"}; assert not missing, sorted(missing)"
    ln -s /reference.so /tmp/libz.so.1
    for helper in zcalloc zcfree z_errmsg; do grep "^$helper " symbols >/dev/null; done
    gcc -O2 -I/orig /checker/wrappers.c /reference.so -o original
    LD_LIBRARY_PATH=/tmp ./original > original.out
    gcc -O2 -I/orig /checker/wrappers.c /tmp/block.so /orig/adler32.c /orig/crc32.c -Wl,-E -Wl,--no-as-needed /reference.so -o port
    LD_LIBRARY_PATH=/tmp ./port > port.out
    cmp original.out port.out
    printf "{\"wrapperSymbols\":13,\"comparedBytes\":%s}\n" "$(wc -c <port.out)"'
