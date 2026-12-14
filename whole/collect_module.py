"""Import an accepted Boulder product and its generating receipt without replacing prior results."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

def collect(name,run,baselines,repair=False):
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
    if key=="zstd":
        slices=json.loads((here/key/"encoder-slices.json").read_text())
        if (part:=slices.get(name.split("-",1)[1])):
            assert set(contract["api"]+contract["internal"])==set(part["symbols"])
    licenses={"png":"LICENSE.md","zstd":"LICENSE","flac":"COPYING.Xiph"}
    dest=here/"results/modules"/name
    if dest.exists():
        current=json.loads((dest/"boulder.json").read_text())
        if repair and current!=receipt:
            seed=current["sourceSha256"]
            assert hashlib.sha256((dest/"lib.rs").read_bytes()).hexdigest() in (seed,receipt["sourceSha256"])
            for attempt in sorted(receipts,key=lambda r:r["round"]):
                assert attempt["seedSha256"]==seed and attempt["responseFormat"]=="edits"
                if attempt["sourceSha256"]:
                    seed=attempt["sourceSha256"]
            assert seed==receipt["sourceSha256"]
            history=dest/("initial-boulder.json" if not (dest/"initial-boulder.json").exists()
                          else "boulder-"+current["sourceSha256"]+".json")
            history.write_text(json.dumps(current,indent=2)+"\n")
            (dest/"repair-rounds.json").write_text(json.dumps(sorted(receipts,key=lambda r:r["round"]),indent=2)+"\n")
            for filename,content in (("lib.rs",source),("boulder.json",(json.dumps(receipt,indent=2)+"\n").encode())):
                temp=dest/(filename+".tmp")
                temp.write_bytes(content)
                temp.replace(dest/filename)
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
    cmd.add_argument("--repair",action="store_true")
    args=cmd.parse_args()
    collect(args.name,args.run,args.baselines,args.repair)
