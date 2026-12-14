"""Compare machine-code integer and pointer returns over symbolic png_info contents."""
import hashlib
import json
import sys
from pathlib import Path

import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat

widths = {
    8: "bit_depth channels color_type compression_type filter_type interlace_type next_frame_blend_op next_frame_dispose_op",
    16: "next_frame_delay_num next_frame_delay_den",
    32: "image_height image_width next_frame_height next_frame_width next_frame_x_offset next_frame_y_offset num_frames num_plays x_pixels_per_meter y_pixels_per_meter pixels_per_meter x_offset_microns y_offset_microns x_offset_pixels y_offset_pixels",
    64: "rowbytes rows signature",
}
ref, port, report = map(Path, sys.argv[1:])
info_address, state_address = 0x62000000, 0x61000000
info = claripy.BVS("info", 384 * 8, explicit_name=True)
results = {}
for width, group in widths.items():
    for suffix in group.split():
        name = "png_get_" + suffix
        for state in (0, state_address):
            for metadata in (0, info_address):
                sides = [paths(binary, name, [state, metadata], signature="unsigned long f(void *, void *)",
                               buffer=(info_address, info), inputs=[info], width=width) for binary in (ref, port)]
                def mismatch(mask):
                    return claripy.Or(*(claripy.And(a, b, x != (y ^ mask)) for a, x in sides[0] for b, y in sides[1]))
                if sat(mismatch(0)) or not sat(mismatch(1)):
                    raise ValueError((name, state, metadata))
        results[name] = dict(returnBits=width, differentReturn="unsat", invertedBitControl="sat")
report.write_text(json.dumps(dict(abi="Linux AMD64 System V, pinned libpng host configuration",
                      referenceSha256=hashlib.sha256(ref.read_bytes()).hexdigest(),
                      candidateSha256=hashlib.sha256(port.read_bytes()).hexdigest(),
                      infoBytes=384, symbolicInfoBits=info.size(), infoAddresses=[0,info_address],
                      pngStructAddresses=[0,state_address], addressCombinationsPerFunction=4,
                      observed="returned bits, no caller memory writes or reads through png_struct",
                      functions=results), indent=2) + "\n")
