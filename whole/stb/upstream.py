"""Use the pinned PNG suite, PNM samples and upstream callback-position test."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

source, reference, candidate = (Path(arg).resolve(strict=True) for arg in sys.argv[1:])
here = Path(__file__).resolve().parent
fixtures = [p for pattern in ("pngsuite/primary/*.png", "pngsuite/16bit/*.png", "pbm/*.pgm", "pbm/*.ppm")
            for p in sorted((source / "tests").glob(pattern))]
if not fixtures:
    raise ValueError("missing upstream fixtures")
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    test = (source / "tests/test_data_after_image.c").read_text()
    for switch in ("#define STB_IMAGE_STATIC\n", "#define STB_IMAGE_IMPLEMENTATION\n"):
        assert test.count(switch) == 1
        test = test.replace(switch, "")
    (work / "callbacks.c").write_text("#include <stdio.h>\n#include <string.h>\n" + test)
    results = {}
    for name, lib in (("c", reference), ("rust", candidate)):
        for driver in (work / "callbacks.c", here / "decode.c"):
            exe = work / (name + "-" + driver.stem)
            subprocess.run(["gcc", "-O2", "-I" + str(source), driver, lib, "-lm", "-o", exe], check=True)
        callback = subprocess.check_output([work / (name+"-callbacks")], text=True)
        if "read pointer is 12 bytes from end" not in callback:
            raise ValueError("caller cannot read trailing data")
        digest = hashlib.sha256()
        with tempfile.TemporaryFile() as decoded:
            subprocess.run([work / (name+"-decode"), *fixtures], stdout=decoded, check=True)
            size = decoded.tell()
            decoded.seek(0)
            while chunk := decoded.read(1 << 20):
                digest.update(chunk)
        results[name] = (digest.hexdigest(), size, callback)
    if results["c"] != results["rust"]:
        raise ValueError(results)
    print(json.dumps(dict(upstreamFixtures=len(fixtures), decodedBytes=size, sha256=digest.hexdigest(),
                          trailingBytes=12, providerSha256=hashlib.sha256(candidate.read_bytes()).hexdigest())))
