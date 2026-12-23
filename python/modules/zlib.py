# Copyright (c) 2026 haruka_apps. MIT License.
import deflate
import io
from binascii import crc32

error = OSError


def decompress(data, wbits=15, bufsize=0):
    def start():
        return deflate.DeflateIO(io.BytesIO(data), deflate.AUTO if wbits > 0 else deflate.RAW, abs(wbits))

    # First only the size: the result then needs no more memory than itself.
    part = bytearray(4096)
    f, n = start(), 0
    while True:
        k = f.readinto(part)
        if not k:
            break
        n += k
    out = bytearray(n)
    start().readinto(out)
    return out


def compress(data, level=-1):
    raise NotImplementedError("zlib.compress is not available on this board")
