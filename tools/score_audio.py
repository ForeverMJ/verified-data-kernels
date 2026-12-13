"""Re-score archived audio proposals against the original frozen verification adapter."""
import argparse
import hashlib
import json
from pathlib import Path
import tempfile
from verify import ROOT, TARGETS, check, run

cli=argparse.ArgumentParser(description=__doc__)
cli.add_argument('cache',type=Path)
cli.add_argument('candidate',nargs='+',type=Path)
args=cli.parse_args()
target=next(r for r in TARGETS if r['key']=='alaw')
rows=[]
for path in args.candidate:
    with tempfile.TemporaryDirectory() as tmp:
        work=Path(tmp)
        source=work/'candidate.rs'
        source.write_text('#![forbid(unsafe_code)]\npub mod audio {\n'+path.read_text()+'\n}')
        lib=work/'libkernels.rlib'
        run('rustc','--edition=2021','-O','-C','panic=abort','--crate-type=rlib','--crate-name=kernels',source,'-o',lib)
        row=check(target,args.cache.resolve(),work,lib,False)
        rows.append(dict(file=path.name,sha256=hashlib.sha256(path.read_bytes()).hexdigest(),**row))
print(json.dumps(rows,indent=2))
