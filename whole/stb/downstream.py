"""Check llama.cpp LLaVA image loading for each provider."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

pin = "74d4f5b041ad837153b0e90fc864b8290e01d8d5"
repo, baseline, candidate = (Path(arg).resolve(strict=True) for arg in sys.argv[1:])
if subprocess.check_output(["git", "-C", repo, "rev-parse", "HEAD"], text=True).strip() != pin:
    raise ValueError("wrong llama.cpp revision")
here = Path(__file__).resolve().parent
with tempfile.TemporaryDirectory() as temp:
    work = Path(temp)
    subprocess.run(["gcc", "-I"+str(baseline/"original"), here/"fixtures.c", "-lm", "-o", work/"fixtures"], check=True)
    subprocess.run([work/"fixtures"], cwd=work, check=True)
    files = sorted(work.glob("rgb.*")) + [baseline/"original/tests/pngsuite/primary/basi0g08.png"]
    results = {}
    for mode in ("bundled", "pinned", "replacement"):
        tree = work/mode
        tree.mkdir()
        source = subprocess.check_output(["git", "-C", repo, "show", pin+":examples/llava/clip.cpp"])
        marker = b"#define STB_IMAGE_IMPLEMENTATION\n"
        assert source.count(marker) == 1
        (tree/"clip.cpp").write_bytes(source if mode == "bundled" else source.replace(marker, b""))
        shutil.copyfile(here/"llava_client.cpp", tree/"main.cpp")
        header = repo/"common/stb_image.h" if mode == "bundled" else baseline/"original/stb_image.h"
        shutil.copyfile(header, tree/"stb_image.h")
        provider = {"bundled": [], "pinned": [baseline/"original.so"], "replacement":[candidate]}[mode]
        cli = tree/"llava"
        subprocess.run(["g++", "-O1", "-std=c++17", "-ffunction-sections", "-fdata-sections",
                        "-I"+str(repo/"examples/llava"), "-I"+str(repo/"ggml/include"),
                        tree/"main.cpp", "-Wl,--gc-sections", *provider, "-o", cli], check=True)
        if mode != "bundled":
            imports = subprocess.check_output(["nm", "-D", "-u", cli], text=True).split()
            assert {"stbi_image_free","stbi_load","stbi_load_from_memory"}.issubset(imports)
        rows = {}
        for path in files:
            for entry in ("file", "bytes"):
                data = subprocess.check_output([cli, entry, path])
                assert len(data) > 8
                rows[path.name+":"+entry] = hashlib.sha256(data).hexdigest()
        results[mode] = rows
    if results["pinned"] != results["replacement"]:
        raise ValueError("replacement changed LLaVA RGB input")
    print(json.dumps(dict(revision=pin, pixelAndDimensionDigests=results["pinned"],
                          pinnedDiffersFromBundled=[k for k in rows if results["bundled"][k]!=results["pinned"][k]],
                          candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest()), indent=2))
