"""Compare one fixed-predictor output on arbitrary current and preceding sample bits."""
from pathlib import Path
import hashlib
import json
import sys
import claripy

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths,sat

ref,port,report=map(Path,sys.argv[1:])
head,out=0x61001000,0x62001000
records={}
for name,word in (("FLAC__fixed_compute_residual",32),("FLAC__fixed_compute_residual_wide",32),
                  ("FLAC__fixed_compute_residual_wide_33bit",64)):
    cases={}
    for order in (1,2,3,4):
        size=(order+1)*word
        data=claripy.BVS("samples",size,explicit_name=True)
        # Lowest-order 32 output bits of the successive finite differences.
        # Memory buffers in paths() are byte strings; AMD64 loads and stores
        # each numerical sample little-endian.
        values = [sample.reversed[31:0] for sample in data.chop(word)]
        for _ in range(order):
            values = [right - left for left, right in zip(values, values[1:])]
        expected = values[0].reversed
        initial = claripy.BVS("initial_output", 32, explicit_name=True)
        args=[head+order*(word//8),1,order,out]
        states=[paths(so,name,args,signature="void f(void *, unsigned long, unsigned long, void *)",
                      buffer=(out,initial),read_buffer=(head,data),inputs=[data,initial],write=True) for so in (ref,port)]
        for provider in states:
            assert not any(sat(claripy.And(guard, result != expected)) for guard, result in provider), (name, order)
        def difference(mask):
            return claripy.Or(*(claripy.And(c,r,x!=(y^mask)) for c,x in states[0] for r,y in states[1]))
        assert not sat(difference(0)) and sat(difference(1)),(name,order)
        cases[order]=dict(symbolicBits=size,cPaths=len(states[0]),rustPaths=len(states[1]),
                          differentOutputWord="unsat",differentFromFiniteDifference="unsat",uncoveredInputs="unsat",invertedBitControl="sat")
    records[name]=cases
report.write_text(json.dumps(dict(abi="Linux AMD64 System V",sourceBuffer=head,outputBuffer=out,
                      outputWords=1,initialOutput="arbitrary 32 bits",inputAccess="read only",scalarRegisters="length and order zero-extended to 64 bits",referenceSha256=hashlib.sha256(ref.read_bytes()).hexdigest(),
                      candidateSha256=hashlib.sha256(port.read_bytes()).hexdigest(),functions=records),indent=2)+"\n")
