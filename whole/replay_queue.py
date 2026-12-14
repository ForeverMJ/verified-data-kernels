"""Collect completed group jobs, then run independent integration and downstream gates."""
import argparse
import hashlib
import json
import os
import shutil
import platform
from pathlib import Path
import subprocess
import sys
import tempfile

from collect_module import collect

here = Path(__file__).resolve().parent
cli = argparse.ArgumentParser()
cli.add_argument("library", choices=["png", "zstd"])
cli.add_argument("queue_prefix", type=Path)
cli.add_argument("baselines", type=Path)
cli.add_argument("rustc", type=Path)
cli.add_argument("evidence", type=Path)
cli.add_argument("--retry",action="store_true",help="Rerun an unchanged source set after a previous failure")
cli.add_argument("--qualify",action="store_true",help="Run the standalone build and symbolic proofs once all modules are available")
args = cli.parse_args()
key = args.library
base = args.baselines.resolve()
rustc = args.rustc.resolve()
evidence = args.evidence.resolve()
evidence.mkdir(parents=True, exist_ok=True)
modules = here / "results/modules"
groups = json.loads((here / key / "remaining.json").read_text())

def required(name):
    return Path(os.environ[name]).resolve(strict=True)

def read(path):
    return json.loads(path.read_text())

if key=="zstd" and not (modules/"zstd-encode/lib.rs").exists():
    groups.update(read(here/"zstd/encoder-slices.json"))
for group in groups:
    dest = modules / (key + "-" + group)
    if dest.exists():
        continue  # Retain later accepted repairs of the same group.
    run = args.queue_prefix.with_name(args.queue_prefix.name + "-" + group) / key
    if (run / "result.json").exists() and read(run/"result.json")["familyAccepted"]:
        collect(key + "-" + group, run, base)

fixed = ["get", "set"] if key == "png" else ["common", "ddict"]
selected = fixed + [group for group in groups if (modules / (key + "-" + group)).is_dir()]
if key=="zstd" and "encode" in selected:
    selected=[name for name in selected if name not in read(here/"zstd/encoder-slices.json")]
sources = {name:hashlib.sha256((modules / (key+"-"+name) / "lib.rs").read_bytes()).hexdigest()
           for name in selected}
source_stamp = hashlib.sha256(json.dumps(sources,sort_keys=True).encode()).hexdigest()
checker_files = sorted(path for path in (here/key).iterdir() if path.suffix in (".py",".c",".json"))
environment_inputs = ["FREETYPE_LIBRARY","PNG_FONT","CTEST"] if key=="png" else [
    "ZSTD_TEST_CLI","ZSTD_DATAGEN","ZSTD_LIBARCHIVE"]
additional = sorted(required("PNG_TEST_BUILD").glob("tests/*.cmake")) if key=="png" else []
if key=="png":
    additional += [required("PNG_TEST_BUILD")/name for name in
                   ("pngtest","pngvalid","pnggetset","pngapngseq","pngunknown","pngstest","pngimage")]
else:
    additional += sorted(required("LIBARCHIVE_INCLUDE").glob("archive*.h"))
inputs = [*checker_files, Path(__file__), rustc,base/key/"original.so", *additional,
          *(required(name) for name in environment_inputs)]
hashes = {str(path):hashlib.sha256(path.read_bytes()).hexdigest() for path in inputs}
stamp = hashlib.sha256(json.dumps([sources,hashes,args.qualify,platform.machine()],sort_keys=True).encode()).hexdigest()
destination = evidence / stamp
if (destination / "passed.json").exists():
    print(destination)
    sys.exit(0)

with tempfile.TemporaryDirectory(dir=evidence) as tmp:
    work = Path(tmp)
    stage = work / "reports"
    stage.mkdir()
    integrated = stage / "integration.json"
    failure = evidence / (stamp + ".failed")
    if (failure/"failure.json").exists() and not args.retry:
        raise SystemExit("Previous failed replay: " + str(failure))
    try:
        if key == "png":
            with integrated.open("w") as output:
                subprocess.run([sys.executable,here/"png/remaining.py",base/key,"--integrated",rustc,*selected],
                               cwd=work,env=dict(os.environ,MIGRATION_PNG_COLORCHECK="1"),stdout=output,check=True)
            lib = work / "libpng18.so.18"
            ref = base/key/"original.so"
            subprocess.run([sys.executable,here/"png/downstream.py",required("FREETYPE_SOURCE"),
                            required("FREETYPE_LIBRARY"),required("PNG_FONT"),ref,lib,stage/"freetype.json"],check=True)
            subprocess.run([sys.executable,here/"png/upstream.py",required("CTEST"),required("PNG_TEST_BUILD"),
                            ref,lib,stage/"upstream.json"],check=True)
            record = read(integrated)
            assert sources == record["rustSources"]
            assert read(stage/"upstream.json")["binarySha256"] == read(stage/"freetype.json")["binarySha256"] == record["binarySha256"]
        else:
            for name in ("ZSTD_TEST_CLI","ZSTD_DATAGEN","ZSTD_LIBARCHIVE","LIBARCHIVE_INCLUDE"):
                required(name)
            subprocess.run([sys.executable,here/"zstd/integrate.py",base/key,rustc,integrated,*selected],
                           cwd=work,check=True)
            record = read(integrated)
            assert sources == record["rustSources"] and record["libarchive"] and record["upstreamCLI"]
    except (AssertionError, subprocess.CalledProcessError) as error:
        failure.mkdir(exist_ok=True)
        for file in stage.iterdir():
            shutil.copyfile(file, failure/file.name)
        (failure/"failure.json").write_text(json.dumps(dict(rustSources=sources,error=str(error)),indent=2)+"\n")
        raise
    retained = record["retainedCObjects"]
    (stage/"passed.json").write_text(json.dumps(dict(sourceSetSha256=source_stamp, replaySha256=stamp, rustSources=sources,
        allConfiguredObjectsReplaced=not retained, binarySha256=record["binarySha256"]), indent=2)+"\n")
    if args.qualify and not retained:
        subprocess.run([sys.executable,here/key/"qualify.py",base/key,rustc,stage,
                        stage/"qualification.json"],check=True)
    if not destination.exists():
        stage.rename(destination)
    print(destination)
