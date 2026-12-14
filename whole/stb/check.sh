#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd); base=$(dirname "$3")
exec bwrap --die-with-parent --unshare-all --new-session --clearenv \
  --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache \
  --proc /proc --dev /dev --tmpfs /tmp --ro-bind "$RUST_TOOLCHAIN" /rust --ro-bind "$base/original" /original \
  --ro-bind "$3" /reference.so --ro-bind "$2" /port.rs --ro-bind "$here" /checker \
  --ro-bind "$base/baseline.json" /contract.json --setenv PATH /rust/bin:/usr/bin --setenv HOME /tmp --chdir /tmp \
  /bin/bash -ec 'rustc --edition 2021 -O --crate-type cdylib /port.rs -o libstb.so
    nm -D --defined-only --format=posix libstb.so > symbols
    python3 -c "import json; missing=set(json.load(open(\"/contract.json\"))[\"exported_functions\"])-{s.split()[0] for s in open(\"symbols\") if s.split()[1]==\"T\"}; assert not missing,sorted(missing)"
    gcc -O2 -I/original /checker/fixtures.c -lm -o fixtures && ./fixtures
    for provider in /reference.so /tmp/libstb.so; do
        gcc -O2 -I/original /checker/decode.c "$provider" -lm -o test
        ./test rgb.* /original/tests/pngsuite/primary/basi0g08.png /original/tests/pngsuite/16bit/basi0g16.png /original/tests/pbm/basi0g16.pgm > "$(basename "$provider").out"
    done
    cmp reference.so.out libstb.so.out
    printf "{\"linkedFunctions\":47,\"decodedBytes\":%s}\n" "$(wc -c <reference.so.out)"'
