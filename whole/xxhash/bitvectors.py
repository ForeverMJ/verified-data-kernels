"""Canonical forms for commutative bit-vector arithmetic."""
import claripy

def normalize(word):
    # AMD64 and Rust often reverse the operands of integer xor or addition.
    # Canonicalize only commutative fixed-width bit-vector operations.
    cache={}
    commutative={"__xor__","__add__","__mul__","__or__","__and__"}
    def visit(node):
        if not isinstance(node,claripy.ast.Base):
            return node
        key=node.hash()
        if key in cache:
            return cache[key]
        if not node.depth or node.depth==1:
            return node
        args=[visit(arg) for arg in node.args]
        if isinstance(node,claripy.ast.BV) and node.op in commutative:
            args.sort(key=lambda arg:arg.hash())
        result=node.make_like(node.op,tuple(args))
        cache[key]=result
        return result
    return visit(word)
