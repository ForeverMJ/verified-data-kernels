"""Repair exhausted Boulder jobs from their most recent compilable-source attempt."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import sys
import time

here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parent))
from collect_module import collect

cli=argparse.ArgumentParser()
for name in ("boulder","baselines","queue_prefix","repair_prefix"):
    cli.add_argument(name,type=Path)
cli.add_argument("--workers",type=int,default=2)
cli.add_argument("--watch",action="store_true")
args=cli.parse_args()
groups=["mt",*json.loads((here/"encoder-slices.json").read_text())]

def job(prefix,name):
    return prefix.with_name(prefix.name+"-"+name)

def latest_attempt(run):
    receipts=sorted(run.glob("round-*/receipt.json"),key=lambda f:int(f.parent.name.split("-")[1]),reverse=True)
    return next((f.parent for f in receipts if (f.parent/"gate.log").exists() and
                 json.loads(f.read_text()).get("sourceSha256")),None)

def repair(name):
    module=here.parent/"results/modules"/("zstd-"+name)
    if module.is_dir():
        return True
    run=job(args.queue_prefix,name)/"zstd"
    result=run/"result.json"
    if not result.exists():
        return False
    if json.loads(result.read_text())["familyAccepted"]:
        # The ordinary collector owns the import of first-pass products.
        return True
    output=job(args.repair_prefix,name)
    if not output.exists():
        seed=latest_attempt(run)
        env=dict(os.environ)
        if seed:
            env.update(MIGRATION_REPAIR_ROUND=str(seed.resolve()),MIGRATION_REPLAY_GATE="1")
        else:
            print(name,"no recorded source; requesting a fresh Boulder generation",flush=True)
        subprocess.run(["bun",here.parent/"run.ts",args.boulder,args.baselines,output,"zstd-"+name,"zstd"],
                       env=env,check=True)
    fixed=output/"zstd/result.json"
    if fixed.exists() and json.loads(fixed.read_text())["familyAccepted"]:
        collect("zstd-"+name,output/"zstd",args.baselines)
    elif fixed.exists():
        print(name,"repair exhausted; see",fixed,flush=True)
    return fixed.exists()

while True:
    with ThreadPoolExecutor(max_workers=args.workers) as pool:
        finished=list(pool.map(repair,groups))
    if not args.watch or all(finished):
        break
    time.sleep(45)
