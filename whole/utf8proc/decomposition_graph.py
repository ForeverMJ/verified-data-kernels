"""Check the finite recursive case-fold and decomposition relation in a pinned database."""
from functools import cache
import struct


def graph_bounds(first, second, properties, words):
    def record(cp):
        return second[first[cp >> 8] + (cp & 255)]

    @cache
    def decode(index):
        cursor = index & 0x3fff
        count = index >> 14
        if count == 3:
            count = words[cursor]
            cursor += 1
        children = []
        for _ in range(count + 1):
            cp = words[cursor]
            cursor += 1
            if (cp & 0xf800) == 0xd800:
                tail = words[cursor]
                assert 0xd800 <= cp <= 0xdbff and 0xdc00 <= tail <= 0xdfff
                cp = 0x10000 + ((cp & 1023) << 10) + (tail & 1023)
                cursor += 1
            children.append(record(cp))
        return tuple(children)

    # Fields at offsets 8 and 10 are uint16 sequence indexes. Including both
    # edges overapproximates any choice of CASEFOLD, COMPAT and NORMALIZE.
    fields = list(struct.iter_unpack("<8xHH12x", properties))
    active = set()

    @cache
    def visit(i):
        if i in active:
            raise ValueError(f"recursive mapping cycle through property {i}")
        active.add(i)
        depth, leaves = 0, 1
        for index in fields[i]:
            if index == 0xffff:
                continue
            children = [visit(child) for child in decode(index)]
            depth = max(depth, 1 + max(d for d, _ in children))
            leaves = max(leaves, sum(n for _, n in children))
        active.remove(i)
        return depth, leaves

    bounds = [visit(i) for i in range(len(fields))]
    return dict(propertyRecords=len(bounds), distinctSequences=decode.cache_info().currsize,
                maxSequenceSteps=max(d for d, _ in bounds),
                maxExpandedLeaves=max(n for _, n in bounds))
