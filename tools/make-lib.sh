#!/bin/bash
# Make lib/ for the firmware from Pyxel's static library (called by build.sh).
#   tools/make-lib.sh PATH/libpyxel_tab5.a
set -e
lib=$(realpath "$1")
cd "$(dirname "$0")/.."
mkdir -p lib
T=xtensa-esp32s3-elf
cp "$lib" lib/all.a
# Without the compiler's own arithmetic: the one in the chip's ROM is faster
# (no waiting for the flash), and libgcc's uses the FPU for square roots.
$T-ar d lib/all.a $($T-ar t lib/all.a | grep '^compiler_builtins')
$T-gcc -nostdlib -r -Wl,--whole-archive lib/all.a -o lib/all.o
$T-nm lib/all.o | awk '$2 ~ /[TBD]/ && $3 ~ /^pyxel_/ { print $3 }' > lib/keep.txt
# The functions in tools/hot.txt go into the internal SRAM. (A line matches a whole
# name, up to a generic part.)
names() { $T-nm -p --defined-only "$@" lib/all.o | sed -nE 's/^[0-9a-f]+ [tT] //p'; }
paste <(names) <(names -C) |
    awk -F'\t' 'NR == FNR { hot[$0]; next }
                { for (h in hot) if ($2 == h || index($2, h "::") == 1 || index($2, h "$") == 1) {
                      print "--rename-section .text." $1 "=.rwtext." $1
                      print "--rename-section .literal." $1 "=.rwtext.literal." $1 } }' tools/hot.txt - > lib/hot.args
# What tools/cold.txt (regular expressions) names stays in the flash when the program
# goes to the PSRAM: reading files, physics... The firmware's build.rs puts
# these sections at the end. Except what tools/warm.txt names: the part of the physics
# that every step needs.
python3 -I - <($T-nm -p --defined-only lib/all.o) <($T-nm -p --defined-only -C lib/all.o) tools/cold.txt tools/warm.txt lib/hot.args >> lib/cold.args <<'END'
import re, sys
real, clear, cold, warm, hot = (open(f).read().splitlines() for f in sys.argv[1:])
cold, warm = (re.compile("|".join("(?:%s)" % c for c in l if c)) for l in (cold, warm))
hot = {l.split()[1].split("=")[0] for l in hot}
for r, c in zip(real, clear):
    r, c = r.split(None, 2), c.split(None, 2)
    if r[1] in "tTwW" and cold.search(c[2]) and not warm.search(c[2]) and ".text." + r[2] not in hot:
        for part in ("text", "literal"):
            print("--rename-section .%s.%s=.cold.%s.%s" % (part, r[2], part, r[2]))
END
# Only pyxel_* can be seen from outside: this object brings its own copy of
# Rust's standard library, the firmware has another.
$T-objcopy --keep-global-symbols=lib/keep.txt @lib/hot.args @lib/cold.args lib/all.o lib/pyxel.o
rm lib/all.a lib/all.o lib/cold.args
# The C library keeps constants of a function in ".literal" next to its
# ".text". esp-hal's linker script puts ".literal" of everything first, too
# far away. Under these names they stay together.
for name in libm.a libc.a libgcc.a; do
    $T-objcopy --rename-section .literal=.literal.c --rename-section .text=.text.c \
        --weaken-symbol=__stack_chk_fail "$($T-gcc -print-file-name=$name)" lib/$name
done
ls -l lib
