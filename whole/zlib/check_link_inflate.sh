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
    python3 -c "expected=set(open(\"/checker/inflate-symbols.txt\").read().split()); missing=expected-{l.split()[0] for l in open(\"symbols\") if l.split()[1]==\"T\"}; assert not missing, sorted(missing)"
    python3 -c "rows={r[0]:r[1:] for r in map(str.split,open(\"symbols\"))}; assert not {\"crc32\",\"adler32\",\"zcalloc\",\"zcfree\"}.intersection(rows); assert rows[\"inflate_copyright\"][0]==\"R\" and int(rows[\"inflate_copyright\"][2],16)==49"
    ln -s /reference.so /tmp/libz.so.1
    python3 /checker/streams.py /tmp
    gcc -O2 -I/orig /checker/stream.c /reference.so -o original
    LD_LIBRARY_PATH=/tmp ./original /tmp/*.def > original.out
    gcc -O2 -I/orig /checker/stream.c /tmp/block.so /orig/adler32.c /orig/crc32.c /orig/zutil.c -Wl,-E -o port
    ./port /tmp/*.def > port.out
    cmp original.out port.out
    printf "{\"inflateSymbols\":21,\"comparedBytes\":%s}\n" "$(wc -c <port.out)"'
