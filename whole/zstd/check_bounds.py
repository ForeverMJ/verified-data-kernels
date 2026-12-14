"""Exhaust every 32-bit parameter ID and compare all three returned struct fields."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import hashlib
import json
import subprocess
import sys
import tempfile

base,lib,report=(Path(x).resolve() for x in sys.argv[1:])
ref=base/"original.so"
with tempfile.TemporaryDirectory() as tmp:
    exe=Path(tmp)/"bounds"
    subprocess.run(["cc","-O3","-I"+str(base/"original/lib"),Path(__file__).with_name("param_bounds.c"),
                    "-ldl","-o",exe],check=True)
    def run(i):
        out=subprocess.check_output([exe,ref,lib,str(i<<30),str((i+1)<<30)],text=True)
        return tuple(map(int,out.split()))
    with ThreadPoolExecutor(max_workers=2) as pool:
        counts=list(pool.map(run,range(4)))
    checked,cvalid,dvalid=map(sum,zip(*counts))
    assert checked==1<<32 and cvalid and dvalid
    report.write_text(json.dumps(dict(abi="Linux AMD64 System V, 32-bit enum representation",
                       parameterIDsPerFunction=checked,fields=["error","lowerBound","upperBound"],
                       supportedCompressionParameterIDs=cvalid,supportedDecompressionParameterIDs=dvalid,
                       originalSha256=hashlib.sha256(ref.read_bytes()).hexdigest(),
                       candidateSha256=hashlib.sha256(lib.read_bytes()).hexdigest()),indent=2)+"\n")
