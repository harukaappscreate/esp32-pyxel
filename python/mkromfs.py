#!/usr/bin/env python3
"""Put the folders of games into a ROMFS image: mkromfs.py MICROPYTHON OUT GAME_DIR..."""
import os
import sys

mpy, out, dirs = sys.argv[1], sys.argv[2], sys.argv[3:]
sys.path.insert(0, os.path.join(mpy, "tools", "mpremote"))
from mpremote.romfs import VfsRomWriter  # noqa: E402


def add(writer, path):
    for name in sorted(os.listdir(path)):
        if name.startswith(".") or name == "__pycache__":
            continue
        p = os.path.join(path, name)
        if os.path.isdir(p):
            writer.opendir(name)
            add(writer, p)
            writer.closedir()
        else:
            with open(p, "rb") as f:
                writer.mkfile(name, f.read())


outer = VfsRomWriter()
for d in dirs:
    # Each game is an image of its own: the launcher mounts it as /game. (The
    # current folder can only be the top of a ROMFS.)
    w = VfsRomWriter()
    add(w, d)
    outer.mkfile(os.path.basename(d.rstrip("/")) + ".romfs", w.finalise())
data = outer.finalise()
with open(out, "wb") as f:
    f.write(data)
print(out, len(data), "bytes")
