"""Run the pinned upstream decoder and encoder tests through the public shared ABI."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile


def verify(base, candidate):
    source = base / "original"
    original = base / "original.so"
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        driver = root / "main.c"
        driver.write_text('#include "encoders.h"\n#include "decoders.h"\n'
                          'int main(void) { return !(test_decoders() && test_encoders()); }\n')
        tests = source / "src/test_libFLAC"
        common = source / "src/test_libs_common"
        executable = root / "codec_tests"
        subprocess.run(["cc", "-O2", "-DHAVE_CONFIG_H", "-I"+str(base/"build"),
                        "-I"+str(source/"include"), "-I"+str(common/"include"), "-I"+str(tests),
                        driver, tests/"decoders.c", tests/"encoders.c", common/"metadata_utils.c",
                        common/"file_utils_flac.c", source/"src/share/grabbag/file.c", original,
                        "-lm", "-o", executable], check=True)
        logs = []
        for side, provider in (("original", original), ("candidate", candidate)):
            work = root / side
            work.mkdir()
            (work/"libFLAC.so.14").symlink_to(provider)
            env = dict(os.environ, LD_LIBRARY_PATH=str(work), LD_BIND_NOW="1")
            listing = subprocess.check_output(["ldd", executable], text=True, env=env)
            resolved = [Path(row[2]).resolve() for line in listing.splitlines()
                        if (row := line.split())[:2] == ["libFLAC.so.14", "=>"]]
            if resolved != [provider]:
                raise ValueError(f"{side} loaded {resolved}, expected {provider}")
            logs.append(subprocess.check_output([executable], cwd=work, env=env))
        if logs[0] != logs[1] or logs[0].count(b"OK\n") != 590:
            raise ValueError("upstream codec output differs or the pinned checks are incomplete")
    return dict(originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
                candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest(),
                upstreamTests=["test_decoders", "test_encoders"], outputBytes=len(logs[0]),
                okLines=logs[0].count(b"OK\n"), outputSha256=hashlib.sha256(logs[0]).hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for key in ("base", "candidate", "report"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(verify(args.base.resolve(), args.candidate.resolve()), indent=2)+"\n")
