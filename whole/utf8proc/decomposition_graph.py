"""Check the finite recursive case-fold and decomposition relation in a pinned database."""
from functools import cache
import struct


def graph_bounds(first, second, properties, words):
    def record(cp):
        return second[first[cp >> 8] + (cp & 255)]

    def assigned_child(cp):
        if not 0 <= cp <= 0x10ffff or 0xd800 <= cp <= 0xdfff:
            raise ValueError(f"invalid decomposition child U+{cp:04X}")
        index = record(cp)
        category, = struct.unpack_from("<h", properties, 24*index)
        if category == 0:
            raise ValueError(f"unassigned decomposition child U+{cp:04X}")
        return index

    sequence_targets = set()
    sequence_prefixes = {}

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
            children.append(assigned_child(cp))
            sequence_targets.add(cp)
        return tuple(children)

    # Fields at offsets 8 and 10 are uint16 sequence indexes. Including both
    # edges overapproximates any choice of CASEFOLD, COMPAT and NORMALIZE.
    fields = list(struct.iter_unpack("<8xHH12x", properties))
    # Both source implementations clear LUMP on the recursive substitution.
    # Every replacement listed in their punctuation/space/newline rules is
    # terminal once LUMP is cleared, including when CASEFOLD is still set.
    lump_targets = sorted(map(ord, "\n '-/:<>\\^_`|~"))
    for cp in lump_targets:
        assert fields[assigned_child(cp)] == (0xffff, 0xffff)
    hangul_records = {record(cp) for cp in range(0xac00, 0xd7a4)}
    active = set()

    @cache
    def visit(i):
        if i in active:
            raise ValueError(f"recursive mapping cycle through property {i}")
        active.add(i)
        depth, leaves = 0, 1
        # A Hangul terminal emits up to three Jamo. Any other terminal
        # emits at most its scalar and one boundary marker. A LUMP target
        # is outside Hangul and follows the same two-word bound.
        output_words = 3 if i in hangul_records else 2
        for index in fields[i]:
            if index == 0xffff:
                continue
            children = [visit(child) for child in decode(index)]
            depth = max(depth, 1 + max(d for d, _, _ in children))
            leaves = max(leaves, sum(n for _, n, _ in children))
            # Each successful child count lies between zero and its bound.
            # The compiled helpers add these counts in child order, including
            # after capacity is exhausted. Check every intermediate offset.
            prefix_words = 0
            for _, _, child_bound in children:
                prefix_words += child_bound
                if 4 * prefix_words > (1 << 63) - 1:
                    raise ValueError(f"word offset exceeds signed LP64 range at sequence {index}")
            sequence_prefixes[index] = (len(children), prefix_words)
            output_words = max(output_words, prefix_words)
        active.remove(i)
        return depth, leaves, output_words

    bounds = [visit(i) for i in range(len(fields))]
    return dict(propertyRecords=len(bounds), distinctSequences=decode.cache_info().currsize,
                checkedChildAdditions=sum(n for n, _ in sequence_prefixes.values()),
                maxSequenceWordOffset=max(w for _, w in sequence_prefixes.values()),
                maxSequenceByteOffset=4 * max(w for _, w in sequence_prefixes.values()),
                maxSequenceSteps=max(d for d, _, _ in bounds),
                maxExpandedLeaves=max(n for _, n, _ in bounds),
                assignedSequenceTargetScalars=len(sequence_targets),
                terminalLumpTargets=lump_targets,
                maxRecursiveEdgesIncludingLump=1 + max(d for d, _, _ in bounds),
                maxOutputWordsPerScalar=max(w for _, _, w in bounds))
