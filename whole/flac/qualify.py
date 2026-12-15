"""Qualify the full Rust native replacement against its pinned upstream binary."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from build import MODULES
from shared_codecs import verify as verify_shared_codecs

here = Path(__file__).resolve().parent
parser = argparse.ArgumentParser()
for name in ("baseline", "rustc", "sndfile_source", "libsndfile", "flac_cli", "report"):
    parser.add_argument(name, type=Path)
args = parser.parse_args()
base = args.baseline.resolve()
inventory = json.loads((here.parent / "inventory/flac.json").read_text())
pin = inventory["pin"]
assert json.loads((base / "baseline.json").read_text())["pin"] == pin

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    lib = root / "libFLAC.so.14"
    ref = base / "original.so"
    assert digest(ref) == inventory["sha256"]
    record = root / "integration.json"
    subprocess.run([sys.executable, here / "integrate.py", base, args.rustc, args.sndfile_source,
                    args.libsndfile, record, *MODULES, "--artifact", lib], check=True)
    integration = json.loads(record.read_text())
    assert not integration["retainedCObjects"] and len(integration["replacedCObjects"]) == 29
    assert integration["publicSymbols"] == 306
    assert integration["binarySha256"] == integration["downstream"]["candidateSha256"] == digest(lib)
    candidate = root / "standalone.so"
    subprocess.run([sys.executable, here / "build.py", args.rustc, candidate], check=True)
    assert digest(candidate) == digest(lib)
    data_report = root / "data-exports.json"
    subprocess.run([sys.executable, here.parent / "compare_data_exports.py",
                    here.parent / "inventory/flac.json", ref, lib, data_report,
                    "--require-matching-permissions"], check=True)
    data = json.loads(data_report.read_text())
    assert data["sha256"] == {"original": digest(ref), "candidate": digest(lib)}
    reports = {"dataExports": data, "sharedCodecTests": verify_shared_codecs(base, lib)}
    for name, checker, extra in (("streams", here/"streams.py", [args.flac_cli]),
                                 ("scalar", here.parent/"prove_scalars.py", []),
                                 ("residual", here/"prove_residual.py", [])):
        out = root / (name + ".json")
        subprocess.run([sys.executable, checker, *extra, ref, lib, out], check=True)
        reports[name] = json.loads(out.read_text())
        assert reports[name]["candidateSha256"] == digest(lib)
    assert len(reports["streams"]["cases"]) == 36 and not reports["streams"]["disagreements"]
    assert len(reports["scalar"]["functions"]) == len(reports["residual"]["functions"]) == 3
    result = dict(pin=pin, generatedModules=integration["rustModuleSources"], binarySha256=digest(lib),
                  originalSha256=digest(ref), nativeReplacementAccepted=True, wholeLibraryAccepted=False,
                  integration=integration, **reports)
    args.report.write_text(json.dumps(result, indent=2) + "\n")
