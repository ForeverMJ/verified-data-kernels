"""Apply the checked direct-batch contract at its compiled caller boundaries."""
import claripy

from prove_crossing3 import STATE, sat, normalize


class DirectInput:
    def __init__(self, source, length, size, key, position, state_address):
        self.state_address=state_address
        self.source=source
        self.size=size
        self.key=key
        self.position=position
        self.stripe_bytes=(length-1)&~63
        self.cursor=source+self.stripe_bytes
        self.end=source+length
        self.buffer_tail=claripy.BVS("previous_input_stripe",512,explicit_name=True)
        self.result=claripy.BVS("batch_result_lanes",512,explicit_name=True)
        raw=claripy.BVS("batch_result_position",64,explicit_name=True)
        self.block=claripy.LShR(size-64,3)
        self.result_pos=claripy.If(raw.ULT(self.block),raw,claripy.BVV(0,64))
        self.incoming=[]

    def install(self,project,rust,local_key=None):
        key = self.key if local_key is None else local_key
        base=project.loader.main_object.mapped_base
        start,end=(0x1643b,0x16440) if rust else (0x291e,0x2cb9)
        if rust:
            ins,=project.arch.capstone.disasm(project.loader.memory.load(base+start,5),base+start)
            assert ins.mnemonic=="call" and ins.operands[0].imm==base+0x152e0
        def apply(s):
            r=s.regs
            stack=s.solver.eval_one(r.rsp)
            acc=stack+(48 if rust else 16)
            slot=stack+24 if rust else STATE+520
            word=lambda addr:s.memory.load(addr,8,endness="Iend_LE")
            conditions=[word(slot)==self.position,self.position.ULT(self.block),(acc&15)==0]
            if rust:
                conditions.extend([r.rdi==acc,r.rsi==slot,r.rdx==self.block,r.rcx==self.source,
                                   r.r8==self.stripe_bytes,r.r9==key,word(stack)==self.size])
            else:
                conditions.extend([r.rbx==self.state_address,r.r8==self.state_address+256,r.r11==self.source,r.r15==self.end,
                                   r.rbp==key,word(STATE+536)==self.block,word(STATE+544)==self.size-64])
            # Each conjunct is independently required. Splitting avoids asking
            # Z3 to solve a disjunction across unrelated symbolic address terms.
            for index, condition in enumerate(conditions):
                assert not s.solver.satisfiable(extra_constraints=[claripy.Not(condition)]), (
                    "direct batch precondition", "rust" if rust else "c", index)

            self.incoming.append(s.memory.load(acc,64))
            s.memory.store(acc,self.result,size=64)
            s.memory.store(slot,self.result_pos,size=8,endness="Iend_LE")
            if rust:
                for reg in ("rax","rdi","rsi","rdx","rcx","r8","r9","r10","r11"):
                    setattr(r,reg,claripy.BVS("consume_"+reg,64))
            else:
                r.r11=self.cursor
                r.rax=self.state_address+448
                # Batch locals in the bottom two stack words are dead here.
                s.memory.store(stack,claripy.BVS("batch_locals",128),size=16)
                for reg in ("rdi","rsi","rdx","rcx","r9","r10","r12","r13","r14","rbp"):
                    setattr(r,reg,claripy.BVS("batch_"+reg,64))
            for i in range(16):
                setattr(r,f"ymm{i}",claripy.BVS("batch_vector",256))
            r.cc_op=0
            r.cc_dep1=claripy.BVS("batch_flags",64)
        project.hook(base+start,apply,length=end-start)
        return base+start

    def compare_incoming(self):
        assert len(self.incoming)==2
        for i in range(8):
            a,b=[normalize(claripy.simplify(v.get_bytes(i*8,8))) for v in self.incoming]
            assert not sat(a!=b)
