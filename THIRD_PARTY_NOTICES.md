# Third-party notices / サードパーティのライセンス表示

`dist/` の書き込みファイルに入っているもの、または、ソースとしてこのリポジトリに入っているもののうち、他者の著作物の一覧です。ライセンス文の全文は `licenses/` にあります（ソースに同梱のものは、そのフォルダにも）。

This file lists third-party software that is linked into the images in `dist/`
or included as source in this repository. Full license texts are in `licenses/`
or next to the sources.

## 1. Pyxel

- https://github.com/kitao/pyxel (pyxel-core 3.0.6, upstream commit 66c3a9f)
- Copyright (c) 2018-2026 Takashi Kitao. License: MIT — `licenses/pyxel/LICENSE`, `engine/LICENSE-pyxel`
- `engine/pyxel-core` is a changed copy (docs/how_it_works.md says what was changed). It contains the Pyxel logo
  (`src/assets/pyxel_logo_152x64.png`) and Pyxel's font and palette, which are part of Pyxel.

## 2. MicroPython

- https://github.com/micropython/micropython (commit 2a26d8e), changed by `python/micropython.patch`. Not included as
  source: `build.sh` fetches it.
- Copyright (c) 2013-2026 Damien P. George and contributors. License: MIT — `licenses/micropython/LICENSE`

Parts of its tree with another author that are linked into the images:

| Part | Copyright | License | Notice |
|---|---|---|---|
| lib/oofatfs (FatFs R0.13c) | 2018 ChaN | BSD-1-Clause style (FatFs license) | `licenses/micropython/oofatfs-NOTICE.txt` |
| lib/re1.5 | 2007-2009 Russ Cox; 2014 Paul Sokolovsky | BSD-3-Clause | `licenses/micropython/re1.5-NOTICE.txt` |
| lib/uzlib | 2003 Joergen Ibsen; 2014-2018 Paul Sokolovsky; 2023 Jim Mussared | Zlib | `licenses/micropython/uzlib-NOTICE.txt` |

## 3. The boot program

- `firmware/bootloader/bootloader.bin` (also at the start of `dist/esp32_pyxel_full.bin`) is the second-stage
  bootloader of ESP-IDF v5.5.2 (https://github.com/espressif/esp-idf), unmodified, built with
  `CONFIG_BOOTLOADER_FLASH_XMC_SUPPORT=n` and `CONFIG_ESP_CONSOLE_USB_SERIAL_JTAG=y`.
- Copyright (c) 2015-2025 Espressif Systems (Shanghai) CO LTD. License: Apache-2.0 — `licenses/esp-idf/LICENSE`;
  ESP-IDF's own list: `licenses/esp-idf/COPYRIGHT.rst`

## 4. Rust crates

- The crates that are linked into the images, with versions, licenses and repositories:
  [licenses/rust-crates/README.md](licenses/rust-crates/README.md) (made by `tools/make_licenses.py` from
  `cargo tree`), with the license files next to it. Where a package has none, the text comes from the crate's
  repository (`licenses/from-repositories/`).
- Three crates are included as changed copies:

| Crate | Folder | License | What was changed |
|---|---|---|---|
| fontdue 0.9.5 | `vendor/fontdue` | MIT OR Apache-2.0 OR Zlib | Makes the shape of a letter when it is needed, not all when a font is opened |
| image 0.25.10 | `vendor/image` | MIT OR Apache-2.0 | One line of the JPEG encoder, on which the compiler for Xtensa stops |
| xtensa-lx-rt 0.23.0 | `firmware/patches/xtensa-lx-rt` | MIT OR Apache-2.0 | `Reset` as one block of assembler, so that its order stays |

- The crates under MPL-2.0 (symphonia\*, option-ext) are used unmodified; their source code is available from
  crates.io and the repositories in the list.
- `firmware/build.rs` started from the template of esp-generate (https://github.com/esp-rs/esp-generate,
  MIT OR Apache-2.0).

## 5. The Rust standard library, newlib and libgcc

- Rust's std, core, alloc and compiler-builtins: MIT OR Apache-2.0, with the notices in
  `licenses/rust-std/COPYRIGHT-library.html`; texts in `licenses/rust-std/licenses/`.
  `tools/rust_std_esp.patch` is a small fix to that source, under the same license.
- newlib (libc and libm of the toolchain): BSD-style licenses — `licenses/newlib/COPYING.NEWLIB`
- libgcc: GPL-3.0 with the GCC Runtime Library Exception 3.1 — `licenses/rust-std/licenses/GCC-exception-3.1.txt`

## 6. Letters of the USB drive screen

- `firmware/src/messages.rs` holds the pictures of a few letters from the Shinonome fonts (東雲フォント, public domain),
  made with `tools/make_messages.py`.

## 7. By haruka_apps (MIT, as this repository)

- `web/vpad-pyxel-dpad.js` from https://github.com/harukaappscreate/web-game-vpad, unmodified
- `games/`, `usb_games/` and parts of `rust/`, `python/` and `include/` from https://github.com/harukaappscreate/pyxel-tab5
- parts of `firmware/` and `crates/` from https://github.com/harukaappscreate/esp32-x68k
- The models in `usb_games/glb_gallery/models/` are examples of https://github.com/harukaappscreate/hakobench
