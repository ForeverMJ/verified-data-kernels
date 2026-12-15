"""Publish reproducible, hash-checked family receipts separately from whole-library status."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

HERE=Path(__file__).resolve().parent

def load(path):
    return json.loads(path.read_text())

def write(path,value):
    path.parent.mkdir(parents=True,exist_ok=True)
    tmp=path.with_suffix(".tmp")
    tmp.write_text(json.dumps(value,indent=2)+"\n")
    tmp.replace(path)

def check_generation(path, digest, gate="merged"):
    receipt=load(path)
    worker=receipt["info"]
    config=worker["config"]
    model="openai/gpt-6.2-sol"
    if (receipt["gate"]!=gate or receipt["sourceSha256"]!=digest or
        worker["model"]!=model or worker["pure"] is not True or worker["exit"]!=0 or
        worker["timeout"] is not False or worker["strays"]!=0 or
        config.get("model")!=model or config.get("plugin")!=[] or config.get("mcp")!={} or
        config.get("instructions")!=[] or config.get("enabled_providers")!=["openai"] or
        config.get("permission")!={"*":"deny"} or config.get("share")!="disabled"):
        raise ValueError(f"generation receipt does not match the qualified source and worker: {path}")

def native_artifact(key, inventory, qualification, proof):
    if key not in {"xxhash","utf8proc"}:
        return qualification, proof.get("binarySha256") or proof["candidateSha256"]
    release=qualification.with_name("release-native.json")
    native=load(release)
    symbolic=load(qualification.with_name("cargo-release-proof.json"))
    if key=="xxhash":
        digest=native["downstream"]["replacementSha256"]
        reference=symbolic["originalSha256"]
        assert native["suite"]==proof["suite"] and native["mixedStateCases"]==proof["mixedStateCases"]
        assert native["downstream"]["cases"]==proof["downstream"]["cases"]
    else:
        digest=native["candidateSha256"]
        reference=symbolic["sourceSha256"]
        assert native["pin"]==inventory["pin"] and native["originalSha256"]==reference
        assert native["nativeGate"]==proof["nativeGate"]
        assert native["unicodePrograms"]==proof["conformancePrograms"]
        consumer=proof["downstream"]
        assert native["downstream"]==dict(revision=consumer["revision"],test=consumer["test"],
                                          bytes=consumer["equalDatasetBytes"],sha256=consumer["sha256"])
        pair=dict(original=reference,candidate=digest)
        callbacks=load(qualification.with_name("decompose-callbacks.json"))
        assert callbacks.pop("sha256")==pair
        assert native["decompositionCallbacks"]==callbacks
        data=load(qualification.with_name("data-exports.json"))
        assert data["pin"]==inventory["pin"] and data["sha256"]==pair
        assert not data["permissionDifferences"] and native["dataPermissions"]==data["referencePermissions"]
        tables=qualification.parents[1]/"src/tables.rs"
        assert hashlib.sha256(tables.read_bytes()).hexdigest()==proof["unicodeTableSourceSha256"]
    if reference!=inventory["sha256"] or digest!=symbolic["candidateSha256"]:
        raise ValueError(f"{key} native and symbolic release images differ")
    return release, digest

def collect(jobs,dest):
    if not __debug__:
        raise RuntimeError("ledger checks require Python assertions")
    rows=[]
    for target in load(HERE.parent/"trial/targets.json"):
        key=target["key"]
        if key=="fp16":
            path=dest/"proofs/fp16-host.json"
            receipt=path if path.exists() else HERE/"results/proofs/fp16-host.json"
            if hashlib.sha256(receipt.read_bytes()).hexdigest() != "f56b76ddbd89ca082d7d6962db54521b9611fd8b476c847c3ed4c30bdc40d3f9":
                raise ValueError("FP16 receipt differs from the audited release")
            proof=load(receipt)
            if not path.exists(): write(path,proof)
            assert proof["pin"]==target["pin"]
            rows.append(dict(key=key,pin=target["pin"],nativeReplacementAccepted=True,wholeLibraryAccepted=True,
                             evidence=proof["evidence"],candidate=proof["candidate"],
                             wholeLibraryEvidence=str(path.relative_to(dest))))
            continue
        inv=load(HERE/"inventory"/(key+".json"))
        assert inv["pin"]==target["pin"]
        accepted=[]
        receipt_file=dest/"receipts"/(key+".json")
        attempts=load(receipt_file) if receipt_file.exists() else []
        for rec in attempts:
            if rec["gate"]=="merged":
                code=(dest/"candidates"/key/"lib.rs").read_bytes()
                assert hashlib.sha256(code).hexdigest()==rec["sourceSha256"]
                accepted=sorted(rec["counts"])
        for turn in sorted((jobs/key).glob("round-*")):
            if not (turn/"receipt.json").exists():continue
            rec=load(turn/"receipt.json")
            if rec not in attempts:attempts.append(rec)
            if rec["gate"]!="merged":continue
            repo=jobs/key/"product"
            src=subprocess.check_output(["git","-C",repo,"show","main:lib.rs"])
            assert hashlib.sha256(src).hexdigest()==rec["sourceSha256"]
            accepted=sorted(rec["counts"])
            assert accepted==sorted(load(HERE/"wave.json")[key]["api"])
            path=dest/"candidates"/key
            path.mkdir(parents=True,exist_ok=True);(path/"lib.rs").write_bytes(src)
            shutil.copyfile(HERE.parent/"licenses"/(key+".txt"),path/"LICENSE.upstream")
        row=dict(key=key,upstream=inv["repo"],pin=inv["pin"],declaredHostFunctions=len(inv["declared_host_functions"]),
                 extraExports=len(inv["extra_exported_functions"]),dataExports=len(inv["data_exports"]),
                 acceptedFamilyFunctions=accepted,nativeReplacementAccepted=False,wholeLibraryAccepted=False,attempts=len(attempts))
        qualification=dest/"libraries"/key/"evidence/qualification.json"
        if qualification.exists():
            proof=load(qualification)
            assert proof["pin"]==target["pin"] and proof["nativeReplacementAccepted"]
            if "generatedModules" in proof:
                prefix,modules={"zstd":("zstd",{"common","ddict",*load(HERE/"zstd/remaining.json")}),"png":("png",{"get","set","core","io","reader","readutil","transforms","readtrans","writer","writeutil"}),"flac":("flac",{"format","metadata","iterators","bitio","framing","decoder","encoder","simd","support","lpc"}),"lz4":("lz4",{"block","hc","frame","hash"}),"deflate":("zlib",{"adler-host","crc-host","wrappers","encode","gzip","inflate"})}[key]
                if key=="zstd" and "encode" not in proof["generatedModules"]:
                    modules=(modules-{"encode"})|set(load(HERE/"zstd/encoder-slices.json"))
                assert set(proof["generatedModules"])==modules
                for name,digest in proof["generatedModules"].items():
                    module=dest/"modules"/(prefix+"-"+name)
                    receipt=module/("initial-boulder.json" if key=="deflate" and name=="wrappers" else "boulder.json")
                    assert hashlib.sha256((module/"lib.rs").read_bytes()).hexdigest()==digest
                    check_generation(receipt,digest,"blocked" if receipt.name=="initial-boulder.json" else "merged")
                    if receipt.name=="initial-boulder.json":
                        assert load(module/"recheck.json")["sourceSha256"]==digest
            else:
                digest=proof["generatedSourceSha256"]
                assert hashlib.sha256((dest/"libraries"/key/"src/lib.rs").read_bytes()).hexdigest()==digest
                receipt=qualification.parent/"boulder.json"
                if not receipt.exists():
                    receipt,=[p for p in qualification.parent.glob("round-*.json")
                              if (r:=load(p))["gate"]=="merged" and r["sourceSha256"]==digest]
                check_generation(receipt,digest)
            native,digest=native_artifact(key,inv,qualification,proof)
            row["nativeBinarySha256"]=digest
            row["nativeEvidence"]=str(native.relative_to(dest))
            row["nativeReplacementAccepted"]=True
            row["wholeLibraryEvidence"]=str(qualification.relative_to(dest))
            for witness_path in sorted(qualification.parent.glob("*-counterexample.json")):
                witness=load(witness_path)
                assert witness["pin"]==target["pin"]
                assert any(case["original"]!=case["candidate"] for case in witness["cases"])
                if witness["candidateSha256"]==digest:
                    row["nativeReplacementAccepted"]=False
                    row.setdefault("counterexamples",[]).append(str(witness_path.relative_to(dest)))
        if attempts:write(dest/"receipts"/(key+".json"),attempts)
        rows.append(row)
    write(dest/"status.json",rows)
    return rows

if __name__=="__main__":
    cli=argparse.ArgumentParser();cli.add_argument("jobs",type=Path);cli.add_argument("destination",type=Path);a=cli.parse_args()
    rows=collect(a.jobs,a.destination)
    print("native whole-library replacements",sum(r["nativeReplacementAccepted"] for r in rows),"of",len(rows))
    print("whole-library equivalence accepted for the declared domain",sum(r["wholeLibraryAccepted"] for r in rows),"of",len(rows))
    print("other accepted family symbols",sum(len(r.get("acceptedFamilyFunctions",[])) for r in rows))
