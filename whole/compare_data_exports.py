"""Compare the loaded initial values of every public data object in a frozen host profile."""
import argparse
import ctypes
import hashlib
import json
from pathlib import Path
import subprocess


def snapshot(image, layout):
    nm = subprocess.check_output(["nm", "-D", "--defined-only", "--format=posix", image], text=True)
    objects = {s[0].split("@")[0]: {"nmType": s[1], "bytes": int(s[3], 16)}
               for s in map(str.split, nm.splitlines()) if s[1] in ("B", "D", "R", "V")}
    if objects != layout:
        raise ValueError(f"exported data layout differs in {image}")
    lib = ctypes.CDLL(str(image.resolve()))
    values = {}
    for name, info in objects.items():
        n = info["bytes"]
        # FLAC exports tables of const char pointers, plus two string pointers.
        # Resolve each address in its own ELF before comparing the characters.
        if name.startswith("FLAC__") and (name.endswith("String") or name in ("FLAC__VENDOR_STRING", "FLAC__VERSION_STRING")):
            assert ctypes.sizeof(ctypes.c_void_p) == 8 and n % 8 == 0
            strings = (ctypes.c_char_p * (n // 8)).in_dll(lib, name)
            values[name] = [s.decode("ascii") if s is not None else None for s in strings]
        else:
            values[name] = bytes((ctypes.c_ubyte * n).in_dll(lib, name)).hex()
    return values


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for key in ("inventory", "original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    inventory = json.loads(args.inventory.read_bytes())
    layout = inventory["data_object_layout"]
    hashes = {k:hashlib.sha256(getattr(args,k).read_bytes()).hexdigest() for k in ("original", "candidate")}
    if hashes["original"] != inventory["sha256"]:
        raise ValueError("original ELF differs from frozen inventory")
    left, right = (snapshot(path, layout) for path in (args.original, args.candidate))
    if left != right:
        raise ValueError(f"different initial values: {sorted(k for k in left if left[k] != right[k])}")
    args.report.write_text(json.dumps(dict(sha256=hashes, pin=inventory["pin"], initialValues=left,
        scope="Loaded initial data, public symbol sizes and nm storage classes on Linux AMD64. "
              "Pointer-valued FLAC exports are compared by the strings they reference."), indent=2)+"\n")
