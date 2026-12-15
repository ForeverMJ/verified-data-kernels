#!/bin/bash
# Usage: bash downstream.sh NETCDF_SOURCE NETCDF_BUILD LIBUTF8PROC_SO EMPTY_OUTPUT
set -eu
here=$(cd "$(dirname "$0")" && pwd)
src=$(realpath "$1") build=$(realpath "$2") provider=$(realpath -s "$3")
mkdir "$4"; cd "$4"
archive="$build/libnetcdf.a"
test -f "$archive"
test "$(ar t "$archive" | grep -xc 'utf8proc.c.o')" = 1
cp "$archive" without-utf8proc.a
ar d without-utf8proc.a utf8proc.c.o
# netCDF uses a private nc_ prefix on precisely these two functions.
# Rewrite undefined references in the copy, keeping the original client source intact.
objcopy --redefine-sym nc_utf8proc_iterate=utf8proc_iterate --redefine-sym nc_utf8proc_map=utf8proc_map without-utf8proc.a external.a
for symbol in utf8proc_iterate utf8proc_map; do
  nm -u external.a | grep -q -w "$symbol"
  if nm --defined-only external.a | grep -q -w "$symbol"; then exit 1; fi
done
for mode in original replacement; do
    mkdir "$mode"
    if [[ "$mode" = original ]]; then libs=("$archive"); else libs=(external.a "$provider"); fi
    gcc -I"$build" -I"$src/include" -I"$src/nc_test" "$src/ncdump/tst_utf8.c" \
        "${libs[@]}" -lm -ldl -lpthread -o "$mode/dataset"
    if [[ "$mode" == replacement ]]; then
        PYTHONPATH="$here" LD_LIBRARY_PATH="$(dirname "$provider")" python3 -c 'import sys; from pathlib import Path; from conformance import check_loader; check_loader(Path(sys.argv[1]),Path(sys.argv[2]))' "$mode/dataset" "$provider"
    fi
    (cd "$mode" && LD_LIBRARY_PATH="$(dirname "$provider")" ./dataset)
done
cmp original/tst_utf8.nc replacement/tst_utf8.nc
sha256sum replacement/tst_utf8.nc
