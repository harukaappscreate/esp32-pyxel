# Pyxel apps (.pyxapp): a zip file with a program and its files. It is
# unpacked into the memory, as /app.
# Copyright (c) 2026 haruka_apps. MIT License.
import os
import struct
import sys
import vfs
import zlib

import ramfs


class _Zip:
    def __init__(self, path):
        self.f = f = open(path, "rb")
        size = f.seek(0, 2)
        start = max(0, size - 65557)  # the end record has a comment of up to 64 KB
        f.seek(start)
        tail = f.read()
        i = tail.rfind(b"PK\5\6")
        if i < 0:
            raise ValueError("not a Pyxel app: " + path)
        n, _, at, length = struct.unpack("<HIIH", tail[i + 10 : i + 22])
        self.comment = tail[i + 22 : i + 22 + length].decode()
        f.seek(at)
        self.files = files = {}  # name: (method, size, where)
        for _ in range(n):
            e = struct.unpack("<IHHHHHHIIIHHHHHII", f.read(46))
            files[f.read(e[10]).decode()] = (e[4], e[8], e[16])
            f.seek(e[11] + e[12], 1)

    def read(self, name):
        method, size, at = self.files[name]
        self.f.seek(at + 26)
        a, b = struct.unpack("<HH", self.f.read(4))
        self.f.seek(a + b, 1)
        data = self.f.read(size)
        return zlib.decompress(data, -15) if method else data


def metadata(path):
    """What the author wrote about the app: {"title": ..., "author": ...}"""
    z = _Zip(path)
    z.f.close()
    out = {}
    for line in z.comment.replace("\r", "\n").split("\n"):
        if ":" in line and line[0] != "-":
            key, value = line.split(":", 1)
            out[key.strip()] = value.strip()
    return out


def mount(path):
    """Unpack the app; returns its program (a path)."""
    z = _Zip(path)
    fs = ramfs.RamFs()
    vfs.mount(fs, "/app")
    program = None
    for name in z.files:
        if name.endswith("/") or ".." in name:
            continue
        parts = name.split("/")
        for i in range(1, len(parts)):
            fs.files["/" + "/".join(parts[:i])] = None
        data = z.read(name)
        fs.files["/" + name] = data
        if parts[-1] == ".pyxapp_startup_script":
            program = "/app/" + "/".join(parts[:-1] + [bytes(data).decode().strip()])
    z.f.close()
    if program is None:
        raise ValueError("no startup script in " + path)
    return program


def run(program, name="__main__"):
    folder = program[: program.rindex("/")]
    os.chdir(folder)
    sys.path.insert(0, folder)
    with open(program) as f:
        src = f.read()
    code = compile(src, program, "exec")
    del src
    exec(code, {"__name__": name, "__file__": program})
