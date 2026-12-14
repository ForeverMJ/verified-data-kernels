"""Exercise the unmodified CPython zlib extension, including branching stream state."""
import hashlib
import json
from pathlib import Path
import random
import sys
import zlib

expected = Path(sys.argv[1]).resolve(strict=True)
mapped = [Path(row.split()[-1]).resolve() for row in Path("/proc/self/maps").read_text().splitlines()
          if len(row.split()) == 6 and row.split()[-1].startswith("/")]
assert expected in mapped
rng = random.Random(8412)
cases = {}
for wbits in (-15, 15, 31):
    for level in (0, 1, 6, 9):
        prefix = (b"verified stream\n" * 1536) + rng.randbytes(1239)
        encoder = zlib.compressobj(level, wbits=wbits)
        start = encoder.compress(prefix) + encoder.flush(zlib.Z_SYNC_FLUSH)
        branch = encoder.copy()
        reader = zlib.decompressobj(wbits)
        assert reader.decompress(start) == prefix
        other = reader.copy()
        for index, (enc, dec) in enumerate(((encoder, reader), (branch, other))):
            tail = rng.randbytes(38109) if index else prefix[::-1]
            end = enc.compress(tail) + enc.flush()
            decoded = dec.decompress(end+b"unused", 1024)
            decoded += dec.decompress(dec.unconsumed_tail)
            assert decoded == tail and dec.eof and dec.unused_data == b"unused", (wbits,level,index,len(decoded),len(tail),dec.eof,dec.unused_data[:32])
            assert dec.flush() == b""
            cases[f"{wbits}/{level}/{index}"] = [hashlib.sha256(start+end).hexdigest(), dec.unused_data.hex()]
dictionary = b"image.rgb" * 4096
encoder = zlib.compressobj(zdict=dictionary)
raw = b"image.rgb"*8072
frame = encoder.compress(raw) + encoder.flush()
decoder = zlib.decompressobj(zdict=dictionary)
assert decoder.decompress(frame) + decoder.flush() == raw
cases["dictionary"] = hashlib.sha256(frame).hexdigest()
print(json.dumps(dict(version=zlib.ZLIB_RUNTIME_VERSION, cases=cases),sort_keys=True))
