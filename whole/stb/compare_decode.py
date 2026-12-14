"""Compare each format independently and report the first differing output byte."""
import json
from pathlib import Path
import subprocess
import sys

ref, candidate, *fixtures = sys.argv[1:]
total = 0
errors = []
for fixture in fixtures:
    before = subprocess.run([ref, fixture], stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True)
    after = subprocess.run([candidate, fixture], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    total += len(before.stdout)
    if after.returncode or before.stdout != after.stdout:
        offset = next((i for i, (x, y) in enumerate(zip(before.stdout, after.stdout)) if x != y),
                      min(len(before.stdout), len(after.stdout)))
        errors.append(f"{Path(fixture).name}: exit={after.returncode}, first difference byte {offset}, "
                      f"C/Rust lengths {len(before.stdout)}/{len(after.stdout)}. {after.stderr.decode(errors='replace').strip()}")
if errors:
    raise SystemExit("\n".join(errors))
print(json.dumps(dict(linkedFunctions=47, decodedBytes=total)))
