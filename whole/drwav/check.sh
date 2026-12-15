#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd); base=$(dirname "$3")
exec bwrap --die-with-parent --unshare-all --new-session --clearenv \
  --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache \
  --proc /proc --dev /dev --tmpfs /tmp --ro-bind "$RUST_TOOLCHAIN" /rust --ro-bind "$base/original" /original \
  --ro-bind "$3" /reference.so --ro-bind "$2" /port.rs --ro-bind "$here" /checker \
  --ro-bind "$base/baseline.json" /contract.json --setenv PATH /rust/bin:/usr/bin --setenv HOME /tmp --chdir /tmp \
  /bin/bash -ec 'rustc --edition 2021 -O --crate-type cdylib /port.rs -o libdrwav.so
    nm -D --defined-only --format=posix libdrwav.so > symbols
    python3 -c "import json; difference=set(json.load(open(\"/contract.json\"))[\"exported_functions\"])^{s.split()[0] for s in open(\"symbols\") if s.split()[1]==\"T\"}; assert not difference,sorted(difference)"
    for provider in /reference.so /tmp/libdrwav.so; do
        gcc -O2 -frounding-math -I/original /checker/wave_io.c "$provider" -lm -o test
        ldd ./test | awk "{ print \$1 }" | grep -Fxq "$provider"
        stem=$(basename "$provider")
        ./test --write-size-env > "$stem.env"
        ./test > "$stem.out" 2> "$stem.log" || { cat "$stem.log" >&2; exit 1; }
        grep -Fxq "metadataSizeCases=216" "$stem.log"
        grep -Fxq "fourccBytePairs=262144" "$stem.log"
    done
    if ! cmp -s reference.so.env libdrwav.so.env; then
        while IFS= read -r original && IFS= read -r candidate <&3; do
            if test "$original" != "$candidate"; then
                printf "reference %s\ncandidate %s\n" "$original" "$candidate" >&2
                break
            fi
        done < reference.so.env 3< libdrwav.so.env
        for provider in /reference.so /tmp/libdrwav.so; do
            echo "$provider floating-point instructions:" >&2
            objdump -d --no-show-raw-insn --disassemble=drwav_target_write_size_bytes "$provider" |
                grep -E "cvtsi2sd|mulsd|comisd|subsd|cvttsd2si|[[:space:]]jae[[:space:]]" | cut -d "#" -f1 >&2
        done
        exit 1
    fi
    cmp reference.so.out libdrwav.so.out
    printf "{\"linkedFunctions\":94,\"roundTripBytes\":%s,\"fourccBytePairs\":%s}\n" "$(wc -c <reference.so.out)" "$(sed -n s/^fourccBytePairs=//p libdrwav.so.log)"'
