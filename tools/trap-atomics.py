#!/usr/bin/env python3
"""Replace the atomic instruction of an object file: trap-atomics.py FILE.o

The ESP32-S3 cannot do S32C1I ("store if equal") on data in PSRAM, but Pyxel's
counters and locks shall be allowed there. Each S32C1I becomes an instruction
that does not exist, with the same registers and offset. The processor then
calls `__exception` of the firmware (main.rs), which does the same for any
address.
"""
import re
import subprocess
import sys

path = sys.argv[1]
T = "xtensa-esp32s3-elf-"


def run(*args):
    return subprocess.run([T + args[0], *args[1:], path], check=True, capture_output=True, text=True).stdout


offsets = {}  # of the sections in the file
for name, at in re.findall(r"^\s*\d+ (\S+)\s+\w{8}\s+\w{8}\s+\w{8}\s+(\w{8})", run("objdump", "-wh"), re.M):
    assert name not in offsets, name
    offsets[name] = int(at, 16)
data = bytearray(open(path, "rb").read())
section, n = None, 0
for line in run("objdump", "-d").splitlines():
    if line.startswith("Disassembly of section "):
        section = line[23:-1]
    m = re.match(r"\s*([0-9a-f]+):\s+([0-9a-f]{6})\s+s32c1i\s", line)
    if m:
        at = offsets[section] + int(m[1], 16)
        old = int(m[2], 16)
        assert int.from_bytes(data[at : at + 3], "little") == old and old & 0xF00F == 0xE002
        data[at : at + 3] = (old & ~0xF000 | 0x3000).to_bytes(3, "little")
        n += 1
open(path, "wb").write(data)
print(f"{path}: {n} atomic instructions replaced")
