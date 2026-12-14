"""Check an unchanged zstd CLI against each LZ4 provider, including cross-decoding."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import random
import subprocess
import tempfile


def compare(cli, original, candidate):
    tests = []
    imports = subprocess.check_output(["nm", "-D", "-u", cli], text=True).split()
    required = {"LZ4F_decompress", "LZ4F_compressUpdate", "LZ4F_compressEnd"}
    if not required.issubset(imports):
        raise ValueError("zstd must import the LZ4 frame codec")
    with tempfile.TemporaryDirectory() as tmp:
        envs = []
        for idx, binary in enumerate((original, candidate)):
            folder = Path(tmp) / str(idx)
            folder.mkdir()
            for soname in ("liblz4.so", "liblz4.so.1"):
                (folder / soname).symlink_to(binary.resolve(strict=True))
            env = dict(os.environ, LD_LIBRARY_PATH=str(folder))
            loaded = subprocess.check_output(["ldd", cli], env=env, text=True)
            if not any(line.split()[0] in ("liblz4.so", "liblz4.so.1") and
                       Path(line.split()[2]).resolve(strict=True) == binary.resolve()
                       for line in loaded.splitlines() if "=>" in line):
                raise ValueError("client did not load selected LZ4 provider")
            envs.append(env)
        def run(env, flags, data):
            return subprocess.run([cli, "-q", "-c", *flags], env=env, input=data,
                                  stdout=subprocess.PIPE, check=True).stdout
        for data in (b"", b"x", bytes(range(256))*256, random.Random(17).randbytes(280009),
                     b"compress and decompress\n"*37493):
            frames = [run(e, ["--format=lz4"], data) for e in envs]
            if frames[0] != frames[1]:
                raise ValueError(f"frame mismatch for length {len(data)}")
            for e, frame in zip(envs, reversed(frames)):
                if run(e, ["-d"], frame) != data:
                    raise ValueError("cross-decoding failed")
            tests.append(dict(bytes=len(data), frameBytes=len(frames[0]),
                              sha256=hashlib.sha256(frames[0]).hexdigest()))
    return {"downstream": "zstd CLI", "consumerSha256": hashlib.sha256(cli.read_bytes()).hexdigest(),
            "candidateSha256": hashlib.sha256(candidate.read_bytes()).hexdigest(), "cases": tests}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("cli", "reference", "replacement"):
        p.add_argument(name, type=Path)
    a = p.parse_args()
    print(json.dumps(compare(a.cli, a.reference, a.replacement), indent=2))
