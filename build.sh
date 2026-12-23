#!/bin/bash
# Build everything: ./build.sh  ->  dist/*.bin
#
# Needs (README.md says more): Rust with the `esp` toolchain (espup install,
# then `source ~/export-esp.sh`), espflash, git, make, gcc and Python 3.
#
# Copyright (c) 2026 haruka_apps. MIT License.
set -e
cd "$(dirname "$0")"
ROOT=$PWD
MPY=${MPY:-$ROOT/work/micropython}
MPY_COMMIT=2a26d8e3d7f102baac152a719ad7b29447ce8fa8
CARGO_DIR=${CARGO_HOME:-$HOME/.cargo}
SYSROOT=$(rustc +esp --print sysroot)
command -v xtensa-esp32s3-elf-gcc > /dev/null || export PATH="$SYSROOT/xtensa-esp-elf/bin:$PATH"

# Folder names of this computer do not go into the programs.
REMAP="--remap-path-prefix=$ROOT=esp32-pyxel --remap-path-prefix=$CARGO_DIR=cargo --remap-path-prefix=$SYSROOT=rust"
export CFLAGS_xtensa_esp32s3_espidf="-ffile-prefix-map=$ROOT=esp32-pyxel -ffile-prefix-map=$CARGO_DIR=cargo"
export CFLAGS_xtensa_esp32s3_none_elf="-ffile-prefix-map=$ROOT=esp32-pyxel"

echo "== 1. MicroPython"
if [ ! -d "$MPY" ]; then
    mkdir -p "$(dirname "$MPY")"
    git clone -q https://github.com/micropython/micropython "$MPY"
    git -C "$MPY" checkout -q $MPY_COMMIT
    make -C "$MPY/mpy-cross" -j4 > /dev/null  # before the changes, which are for the board only
    git -C "$MPY" apply "$ROOT/python/micropython.patch"
fi

echo "== 2. Pyxel's Rust core"
STD=$SYSROOT/lib/rustlib/src/rust/library/std/src/sys/fs/unix.rs
if grep -q 'AT_FDCWD, p.as_ptr(), perm.mode, 0)' "$STD"; then
    echo "The standard library of the esp toolchain needs a small change (one line):"
    echo "  patch -p1 -d \"$SYSROOT/lib/rustlib/src/rust\" < \"$ROOT/tools/rust_std_esp.patch\""
    exit 1
fi
(cd rust && ESP_IDF_VERSION=v5.5 RUSTFLAGS="--cfg espidf_time64 $REMAP" cargo +esp build --release --locked \
    --target xtensa-esp32s3-espidf -Zbuild-std=std,panic_abort -Zbuild-std-features=)
tools/make-lib.sh rust/target/xtensa-esp32s3-espidf/release/libpyxel_tab5.a
python3 tools/trap-atomics.py lib/pyxel.o

echo "== 3. Python"
make -C python -f build.mk MPY="$MPY" -j4
cp python/build/mpy.o lib/
python3 python/mkromfs.py "$MPY" lib/romfs.bin games/star_catcher games/cube_dodge

echo "== 4. The firmware"
firmware() { # OUT FEATURES...
    out=$1; shift
    (cd firmware && ESP_LOG=info ESP_HAL_CONFIG_USE_RWTEXT_LD_HOOK=true \
        RUSTFLAGS="-C link-arg=-nostartfiles $REMAP" \
        cargo +esp build --release --locked --target xtensa-esp32s3-none-elf -Zbuild-std=alloc,core "$@")
    espflash save-image --chip esp32s3 --flash-size 16mb --flash-mode dio --flash-freq 40mhz \
        firmware/target/xtensa-esp32s3-none-elf/release/pyxel-esp32s3 "$out"
}
mkdir -p dist
firmware dist/esp32_pyxel_app_safe.bin --features flash-only
firmware dist/esp32_pyxel_app.bin
# Boot program, partition table and program in one file, for a new board.
espflash save-image --chip esp32s3 --flash-size 16mb --flash-mode dio --flash-freq 40mhz --merge --skip-padding \
    --bootloader firmware/bootloader/bootloader.bin --partition-table firmware/partitions.csv \
    firmware/target/xtensa-esp32s3-none-elf/release/pyxel-esp32s3 dist/esp32_pyxel_full.bin
(cd dist && sha256sum *.bin > SHA256SUMS.txt)
ls -l dist
