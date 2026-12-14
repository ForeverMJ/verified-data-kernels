"""Import an accepted Boulder product and its generating receipt without replacing prior results."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

def collect(name,run,baselines):
    if not re.fullmatch(r"(?:png|zstd|flac)-[a-z0-9-]+",name):
        raise ValueError(name)
    here=Path(__file__).resolve().parent
    key=name.split("-",1)[0]
    base=baselines/key
    result=json.loads((run/"result.json").read_text())
    baseline=json.loads((base/"baseline.json").read_text())
    assert result["key"]==key and result["familyAccepted"] and result["pin"]==baseline["pin"]
    repo=run/"product"
    def git_file(path):
        return subprocess.check_output(["git","-C",repo,"show","main:"+path])
    contract=json.loads(git_file("contract.json"))
    assert contract["pin"]==baseline["pin"] and contract["oracle"]==baseline["sha256"] and contract["api"]==result["api"]
    source=git_file("lib.rs")
    receipts=[json.loads(f.read_text()) for f in run.glob("round-*/receipt.json")]
    merged=[r for r in receipts if r["gate"]=="merged"]
    assert len(merged)==1
    receipt=merged[0]
    assert receipt["sourceSha256"]==hashlib.sha256(source).hexdigest()
    assert receipt["info"]["pure"] and receipt["info"]["model"]=="openai/gpt-6.2-sol" and receipt["info"]["exit"]==0
    groupfile=here/key/"remaining.json"
    if groupfile.exists() and (group:=json.loads(groupfile.read_text()).get(name.split("-",1)[1])):
        assert set(contract["api"]+contract["internal"])==set(group["symbols"])
    licenses={"png":"LICENSE.md","zstd":"LICENSE","flac":"COPYING.Xiph"}
    dest=here/"results/modules"/name
    if dest.exists():
        assert (dest/"lib.rs").read_bytes()==source and json.loads((dest/"boulder.json").read_text())==receipt
        return
    with tempfile.TemporaryDirectory(dir=dest.parent) as parent:
        stage=Path(parent)/name
        stage.mkdir()
        (stage/"lib.rs").write_bytes(source)
        (stage/"boulder.json").write_text(json.dumps(receipt,indent=2)+"\n")
        shutil.copyfile(base/"original"/licenses[key],stage/"LICENSE.upstream")
        stage.rename(dest)

if __name__=="__main__":
    cmd=argparse.ArgumentParser()
    cmd.add_argument("name")
    cmd.add_argument("run",type=Path)
    cmd.add_argument("baselines",type=Path)
    args=cmd.parse_args()
    collect(args.name,args.run,args.baselines)
