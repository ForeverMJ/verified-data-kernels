#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd); base=$(dirname "$3")
exec bwrap --unshare-all --die-with-parent --new-session --clearenv --ro-bind /usr /usr \
  --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 --dir /etc \
  --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache --proc /proc --dev /dev --tmpfs /tmp \
  --ro-bind "$RUST_TOOLCHAIN" /rust --ro-bind "$base" /baseline --ro-bind "$here" /checker \
  --setenv GROUP "$4" --ro-bind "$2" /candidate.rs --setenv PATH /rust/bin:/usr/bin --setenv HOME /tmp --chdir /tmp \
  /bin/bash -ec 'if ! rustc --edition=2021 -O --crate-type=staticlib /candidate.rs -o /tmp/group.a 2>/tmp/rustc.log; then
      cat /tmp/rustc.log >&2
      python3 /checker/layout_diagnostics.py /candidate.rs /tmp/rustc.log
      exit 1
    fi
    cat /tmp/rustc.log >&2
    python3 /checker/remaining.py /baseline "$GROUP" /tmp/group.a'
