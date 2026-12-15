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
    mappings = []
    for line in Path("/proc/self/maps").read_text().splitlines():
        fields = line.split(maxsplit=5)
        if len(fields) == 6 and fields[5] == str(image.resolve()):
            lo, hi = (int(x, 16) for x in fields[0].split("-"))
            mappings.append((lo, hi, fields[1][:3]))

    def mapping(addr, size):
        for lo, hi, permissions in mappings:
            if lo <= addr and addr + size <= hi and permissions.startswith("r"):
                return hi, permissions
        raise ValueError(f"object outside readable provider mapping in {image}")

    values = {}
    access = {}
    for name, info in objects.items():
        n = info["bytes"]
        obj = (ctypes.c_ubyte * n).in_dll(lib, name)
        _, access[name] = mapping(ctypes.addressof(obj), n)
        # FLAC exports tables of const char pointers, plus two string pointers.
        # Resolve each address in its own ELF before comparing the characters.
        if name.startswith("FLAC__") and (name.endswith("String") or name in ("FLAC__VENDOR_STRING", "FLAC__VERSION_STRING")):
            assert ctypes.sizeof(ctypes.c_void_p) == 8 and n % 8 == 0
            pointers = (ctypes.c_void_p * (n // 8)).in_dll(lib, name)
            strings = []
            for addr in pointers:
                if addr is None:
                    strings.append(None)
                    continue
                end, permissions = mapping(addr, 1)
                if permissions != "r--":
                    raise ValueError(f"{name} refers to storage with permissions {permissions}")
                # Read small bounded chunks until the terminator inside this mapping.
                value = bytearray()
                while addr < end:
                    chunk = ctypes.string_at(addr, min(128, end - addr))
                    data, terminator, _ = chunk.partition(b"\0")
                    value.extend(data)
                    if terminator:
                        break
                    addr += len(chunk)
                else:
                    raise ValueError(f"unterminated string referenced by {name}")
                strings.append(value.decode("ascii"))
            values[name] = strings
        else:
            values[name] = bytes(obj).hex()
    return values, access


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for key in ("inventory", "original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    cli.add_argument("--require-matching-permissions", action="store_true")
    args = cli.parse_args()
    inventory = json.loads(args.inventory.read_bytes())
    layout = inventory["data_object_layout"]
    hashes = {k:hashlib.sha256(getattr(args,k).read_bytes()).hexdigest() for k in ("original", "candidate")}
    if hashes["original"] != inventory["sha256"]:
        raise ValueError("original ELF differs from frozen inventory")
    (left, left_access), (right, right_access) = (snapshot(path, layout) for path in (args.original, args.candidate))
    differences = {k: {"original": left_access[k], "candidate": right_access[k]}
                   for k in left_access if left_access[k] != right_access[k]}
    lost_writes = [k for k,v in differences.items() if "w" in v["original"] and "w" not in v["candidate"]]
    if args.require_matching_permissions and differences:
        raise ValueError(f"loaded data permissions differ: {differences}")
    if lost_writes:
        raise ValueError(f"previously writable objects became read-only: {lost_writes}")
    if left != right:
        raise ValueError(f"different initial values: {sorted(k for k in left if left[k] != right[k])}")
    args.report.write_text(json.dumps(dict(sha256=hashes, pin=inventory["pin"], initialValues=left, referencePermissions=left_access,
        permissionDifferences=differences,
        scope="Loaded initial data, public symbol sizes, loaded mapping permissions and nm storage classes on Linux AMD64. "
              "Pointer-valued FLAC exports are compared by the strings they reference."), indent=2)+"\n")
