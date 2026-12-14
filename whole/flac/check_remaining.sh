#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd); base=$(dirname "$3")
cli=()
if [[ -n ${MIGRATION_FLAC_CLI:-} ]]; then cli=(--ro-bind "$MIGRATION_FLAC_CLI" /pinned-flac); fi
exec bwrap --unshare-all --die-with-parent --new-session --clearenv --ro-bind /usr /usr \
  --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 --dir /etc \
  --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache --proc /proc --dev /dev --tmpfs /tmp \
  --ro-bind "$RUST_TOOLCHAIN" /rust --ro-bind "$base" /baseline --ro-bind "$here" /checker \
  "${cli[@]}" --setenv GROUP "$4" --ro-bind "$2" /candidate.rs --setenv PATH /rust/bin:/usr/bin --setenv HOME /tmp --chdir /tmp \
  /bin/bash -ec 'rustc --edition=2021 -O --crate-type=staticlib /candidate.rs -o /tmp/decoder.a
    python3 /checker/remaining.py /baseline "$GROUP" /tmp/decoder.a'
