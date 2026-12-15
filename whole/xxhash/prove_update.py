"""Verify bounded streaming transitions and closure of the state relation."""
import argparse
from concurrent.futures import ProcessPoolExecutor
from functools import partial
import hashlib
import json
from pathlib import Path
import sys

import angr
import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat
from bitvectors import normalize


class Copy(angr.SimProcedure):
    max_bytes = 32

    def run(self, dst, src, length):
        n = self.state.solver.eval_one(length)
        assert 0 <= n <= self.max_bytes
        if n:
            d, s = (self.state.solver.eval_one(arg) for arg in (dst, src))
            assert d+n <= s or s+n <= d
            value = self.state.memory.load(s,n)
            self.state.memory.store(d,value,size=n)
        self.clobber_volatile_registers()
        return dst

    def clobber_volatile_registers(self):
        for reg in ("rcx","rdx","rdi","rsi","r8","r9","r10","r11"):
            setattr(self.state.regs, reg, claripy.BVS("memcpy_clobber_"+reg,64))
        for i in range(16):
            setattr(self.state.regs, f"ymm{i}", claripy.BVS("memcpy_clobber_ymm",256))
        self.state.regs.cc_op = 0
        self.state.regs.cc_dep1 = claripy.BVS("memcpy_condition_flags",64)



def load(binary, copy_class=Copy, *, import_name="memcpy"):
    p = angr.Project(str(binary), auto_load_libs=False, use_sim_procedures=False)
    reloc = p.loader.main_object.imports[import_name]
    addr = reloc.resolvedby.rebased_addr
    assert p.loader.memory.unpack_word(reloc.rebased_addr) == addr
    p.hook(addr, copy_class(), replace=True)
    return p, addr


class CallerCopy(Copy):
    def run(self, dst, src, length):
        n=self.state.solver.eval_one(length)
        assert 0 <= n <= self.max_bytes
        if n:
            # The harness checks the source and destination footprints on these accesses.
            self.state.memory.store(dst,self.state.memory.load(src,n,endness="Iend_BE"),size=n,endness="Iend_BE")
        self.clobber_volatile_registers()
        return dst


def verify_count(task, original, candidate, bits):
    count,state_mod8=task
    size, offset = (48,40) if bits == 32 else (88,72)
    stripe = bits//2
    objects = [load(binary,CallerCopy) for binary in (original,candidate)]
    raw_state=claripy.BVS("state_address",64,explicit_name=True)
    raw_input=claripy.BVS("input_address",64,explicit_name=True)
    state_addr=claripy.If(claripy.And(raw_state!=0,(raw_state&7)==state_mod8,
                           raw_state.ULE((1<<64)-1-size)),raw_state,claripy.BVV(0x60002000+state_mod8,64))
    cases = []
    for length in range(stripe+1):
        state = [claripy.BVS(f"state_{i}",8,explicit_name=True) for i in range(size)]
        # Include every state for which the modulo length and buffer count agree.
        state[0] = (state[0] & (256-stripe)) | count
        state[offset:offset+4] = [claripy.BVV(byte,8) for byte in count.to_bytes(4,"little")]
        blob = claripy.Concat(*state)
        data = claripy.BVS("input_bytes",8*length,explicit_name=True) if length else None
        input_addr=claripy.If(claripy.And(raw_input!=0,raw_input.ULE((1<<64)-1-length)),
                              raw_input,claripy.BVV(0x60004001,64))
        windows=[(input_addr,data,input_addr,length)] if length else []
        outputs = []
        for binary,(project,hook) in zip((original,candidate),objects):
            outcomes = paths(binary, f"XXH{bits}_update", [state_addr,input_addr,length],
                             signature="int f(void *,void *,unsigned long)", buffer=(0x60002000,blob),write_base=state_addr,
                             width=32,write=True,include_write_return=True,
                             read_buffer=(0x60002000,blob),read_base=state_addr,symbolic_read_windows=windows,
                             inputs=[blob,raw_state,raw_input]+([data] if length else []),project=project,permitted_hook=hook)
            for condition, result in outcomes:
                # Result is EAX followed by the complete struct in address order.
                next_count = (count+length)%stripe
                after = result.get_bytes(4+offset,4).reversed
                low = result.get_byte(4) & (stripe-1)
                assert not sat(claripy.And(condition,claripy.Or(after != next_count,low != next_count,
                                                               result.get_bytes(0,4) != 0)))
            outputs.append([(cond,normalize(value)) for cond,value in outcomes])
        def different(mask):
            return claripy.Or(*(claripy.And(a,b,x != (y ^ mask)) for a,x in outputs[0] for b,y in outputs[1]))
        assert not sat(different(0)) and sat(different(1)), count
        cases.append(dict(inputBytes=length, nextBufferedBytes=next_count,
                          referencePaths=len(outputs[0]), candidatePaths=len(outputs[1])))
    return dict(initialBufferedBytes=count,stateAddressMod8=state_mod8,transitions=cases)


def verify_reset(binary, bits):
    size, offset = (48,40) if bits == 32 else (88,72)
    address = 0x60002000
    initial = claripy.BVS("pre_reset_state",size*8)
    seed = claripy.BVS("initial_seed",bits)
    signature = "int f(void *, unsigned " + ("int)" if bits==32 else "long)")
    outcomes = paths(binary,f"XXH{bits}_reset",[address,seed],signature=signature,
                     buffer=(address,initial),write=True,include_write_return=True,
                     inputs=[initial,seed])
    for condition,result in outcomes:
        assert not sat(claripy.And(condition,claripy.Or(result.get_bytes(0,4) != 0,
                       result.get_bytes(4,bits//8) != 0,result.get_bytes(4+offset,4) != 0)))
    return len(outcomes)


def verify(original, candidate, bits, workers):
    stripe = bits//2
    tasks = [(count, residue) for count in range(stripe) for residue in range(0, 8, bits//8)]
    verify_task = partial(verify_count, original=original, candidate=candidate, bits=bits)
    with ProcessPoolExecutor(max_workers=workers) as pool:
        cases=list(pool.map(verify_task, tasks))
    return dict(function=f"XXH{bits}_update", cases=cases, resetPaths=[verify_reset(image,bits) for image in (original,candidate)],
                domain="Zero through one full stripe of arbitrary input bytes per call at arbitrary valid disjoint nonwrapping state and input addresses with native state alignment. Any initial state with valid buffered count equal to total length modulo stripe size.",
                assumption="Both ELF imports named memcpy implement the standard disjoint byte-copy contract.",
                theorem="Return code is zero, all final state bytes match and the count/length invariant is preserved for the next call. Induction covers any finite sequence of updates with zero through one stripe per call at valid addresses.")

if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        cli.add_argument(name,type=Path)
    cli.add_argument("bits",type=int,choices=(32,64))
    cli.add_argument("--workers",type=int,default=2)
    args = cli.parse_args()
    result = verify(args.original,args.candidate,args.bits,args.workers)
    for name in ("original","candidate"):
        result[name+"Sha256"] = hashlib.sha256(getattr(args,name).read_bytes()).hexdigest()
    args.report.write_text(json.dumps(result,indent=2)+"\n")
