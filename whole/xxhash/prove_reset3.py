"""Compare eight XXH3 reset APIs, including the provider-local default secret."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

import angr
import claripy

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat

STATE = 0x60002000
STATE_SIZE = 576


def default_secret(project, rust):
    module = project.loader.main_object
    secrets = [s for s in module.symbols if s.size==192 and
               ("DEFAULT_SECRET" in s.name if rust else s.name=="XXH3_kSecret")]
    secret, = secrets
    assert not module.find_segment_containing(secret.rebased_addr).is_writable
    return secret.rebased_addr, project.loader.memory.load(secret.rebased_addr,192)


def provider(binary, rust):
    project = angr.Project(str(binary), auto_load_libs=False, use_sim_procedures=False)
    module = project.loader.main_object
    for name, reloc in module.imports.items():
        if name.startswith("XXH3_") and "_reset" in name:
            sym = module.get_symbol(name)
            assert sym.is_function and not sym.is_import
            project.loader.memory.pack_word(reloc.rebased_addr, sym.rebased_addr)
    return project,*default_secret(project,rust)


def verify(images):
    providers = [provider(image,i==1) for i,image in enumerate(images)]
    assert providers[0][2]==providers[1][2]
    state = claripy.BVS("initial_state",STATE_SIZE*8,explicit_name=True)
    seed, address, size = [claripy.BVS(name,64,explicit_name=True)
                           for name in ("seed","caller_secret_address","caller_secret_size")]
    raw = claripy.BVS("state_address", 64, explicit_name=True)
    valid = claripy.And(raw != 0, (raw & 63) == 0, raw.ULE((1 << 64)-1-STATE_SIZE))
    state_address = claripy.If(valid, raw, claripy.BVV(STATE,64))
    results = {}
    for bits in (64,128):
        for suffix, types, extra in (
            ("",[],[]),("_withSeed",["unsigned long"],[seed]),
            ("_withSecret",["void *","unsigned long"],[address,size]),
            ("_withSecretandSeed",["void *","unsigned long","unsigned long"],[address,size,seed])):
            name=f"XXH3_{bits}bits_reset"+suffix
            report={}
            for present,old_default,case in ((False,False,"nullState"),(True,False,"sameInitialBytes"),
                                             (True,True,"providerLocalInitialSecret")):
                ptr = state_address if present else 0
                runs=[]
                for image,(project,default,_) in zip(images,providers):
                    initial=(claripy.Concat(state[STATE_SIZE*8-1:64],claripy.BVV(default,64).reversed)
                             if old_default else state)
                    outcomes=paths(image,name,[ptr,*extra],signature="int f("+", ".join(["void *",*types])+")",
                                   width=32,inputs=[state,raw,*extra],project=project,
                                   buffer=(STATE,initial) if present else None,write=present,include_write_return=present,
                                   read_buffer=(STATE,initial) if present else None,
                                   read_base=ptr if present else None,write_base=ptr if present else None)
                    compared=[]
                    for cond,out in outcomes:
                        error=claripy.BoolV(not present)
                        if suffix.startswith("_withSecret"):
                            error=claripy.Or(error,address==0,size.ULT(136))
                        ret=out[out.size()-1:out.size()-32]
                        assert not sat(claripy.And(cond,ret!=claripy.If(error,claripy.BVV(1,32),claripy.BVV(0,32))))
                        if present:
                            if suffix.startswith("_withSecret"):
                                combined=suffix=="_withSecretandSeed"
                                expected_fields=((512,4,0),(516,4,int(combined)),(520,8,0),(528,8,0),
                                                 (536,8,claripy.LShR(size-64,3)),(544,8,size-64),
                                                 (552,8,seed if combined else 0),(568,8,address))
                                mismatch=claripy.Or(*(out.get_bytes(4+off,n).reversed!=value
                                                      for off,n,value in expected_fields))
                                assert not sat(claripy.And(cond,claripy.Not(error),mismatch))
                            if suffix=="_withSeed":
                                inline_fields=((512,4,0),(516,4,1),(520,8,0),(528,8,0),
                                               (536,8,16),(544,8,128),(552,8,seed),(568,8,0))
                                mismatch=claripy.Or(*(out.get_bytes(4+off,n).reversed!=value
                                                      for off,n,value in inline_fields))
                                assert not sat(claripy.And(cond,seed!=0,mismatch))
                            if suffix in ("", "_withSeed"):
                                uses_default = claripy.BoolV(True) if suffix=="" else seed==0
                                default_fields=((512,4,0),(516,4,0),(520,8,0),(528,8,0),
                                                (536,8,16),(544,8,128),(552,8,0),(568,8,default))
                                mismatch=claripy.Or(*(out.get_bytes(4+off,n).reversed!=value
                                                      for off,n,value in default_fields))
                                assert not sat(claripy.And(cond,uses_default,mismatch))
                            # An unsuccessful reset preserves the original state.
                            assert not sat(claripy.And(cond,error,out[STATE_SIZE*8-1:0]!=initial))
                            default_on_success=(claripy.BoolV(True) if suffix=="" else seed==0
                                                if suffix=="_withSeed" else claripy.BoolV(False))
                            use_default=claripy.Or(claripy.And(claripy.Not(error),default_on_success),
                                                   claripy.And(error,claripy.BoolV(old_default)))
                            # The extSecret field is the final eight bytes. Under
                            # this branch prove its exact target before replacing
                            # it with a common identity for comparing both ELFs.
                            field=out[63:0].reversed
                            assert not sat(claripy.And(cond,use_default,field!=default))
                            out=claripy.Concat(out[out.size()-1:64],claripy.If(use_default,claripy.BVV(0,64),out[63:0]))
                        compared.append((cond,out))
                    runs.append(compared)
                def differs(mask):
                    return claripy.Or(*(claripy.And(a,b,x!=(y^mask)) for a,x in runs[0] for b,y in runs[1]))
                assert not sat(differs(0)) and sat(differs(1)),(name,ptr)
                report[case]=[len(run) for run in runs]
            results[name]=report
    reference_secret=providers[0][2]
    expected=[]
    for i in range(0,len(reference_secret),8):
        word=int.from_bytes(reference_secret[i:i+8],"little")
        entry=claripy.BVV(word,64)+(seed if i%16==0 else -seed)
        expected.append(entry.reversed)
    expected=claripy.Concat(*expected)
    initial=claripy.BVS("initial_output",192*8,explicit_name=True)
    cases=[]
    output_raw=claripy.BVS("output_address",64,explicit_name=True)
    for offset in range(16):
        valid=claripy.And(output_raw!=0, (output_raw&15)==offset,
                          output_raw.ULE((1<<64)-1-192))
        output=claripy.If(valid,output_raw,claripy.BVV(STATE+offset,64))
        counts=[]
        for i,(image,(project,_,_)) in enumerate(zip(images,providers)):
            outcomes=paths(image,"XXH3_generateSecret_fromSeed",[output,seed],
                           signature="void f(void *, unsigned long)",width=64,
                           buffer=(STATE+offset,initial),write=True,write_base=output,inputs=[seed,initial,output_raw],
                           project=project,stack_canary=i==0)
            for cond,out in outcomes:
                assert not sat(claripy.And(cond,out!=expected))
                assert sat(claripy.And(cond,out!=(expected^1)))
            counts.append(len(outcomes))
        cases.append(dict(offset=offset,paths=counts))
    return dict(functions=results,generateSecretFromSeed=dict(bytes=192,seedBits=64,alignments=cases), stateBytes=STATE_SIZE, stateAlignment=64,
                domain="Null state or a valid 64-byte aligned state at any nonwrapping address with arbitrary initial bytes or corresponding provider-local default-secret pointers. All 192 output bytes of generateSecret_fromSeed at arbitrary valid nonwrapping addresses. Arbitrary seeds, caller secret addresses and sizes at reset; subsequent secret dereferences are outside this check.",
                observation="Return code and every final state byte. Successful caller-secret resets establish empty counts, stripe position zero, mode, seed, external address and block geometry. Nonzero seeded resets establish empty counts, inline key geometry, mode and seed. Default and zero-seeded resets establish empty counts, key geometry and the provider-local secret pointer. Errors preserve all state bytes. On default-secret branches extSecret must point to the tested ELF's own immutable, byte-identical 192-byte secret. Locally bound XXH3 calls.",
                defaultSecretSha256=hashlib.sha256(providers[0][2]).hexdigest())


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for arg in ("original","candidate","report"):
        cli.add_argument(arg,type=Path)
    a=cli.parse_args()
    result=verify((a.original,a.candidate))
    for key in ("original","candidate"):
        result[key+"Sha256"]=hashlib.sha256(getattr(a,key).read_bytes()).hexdigest()
    a.report.write_text(json.dumps(result,indent=2)+"\n")
