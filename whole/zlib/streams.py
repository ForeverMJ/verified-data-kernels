"""Generate valid raw, zlib and gzip streams independently of the port."""
from pathlib import Path
import random
import sys
import zlib
folder=Path(sys.argv[1])
for i, raw in enumerate((b"", bytes(range(256))*611, random.Random(241).randbytes(51719))):
    for bits in (-15,15,31):
        for level in (0,1,9):
            c=zlib.compressobj(level, zlib.DEFLATED, bits)
            (folder/f"{bits}_{level}_{i}.def").write_bytes(c.compress(raw)+c.flush())
