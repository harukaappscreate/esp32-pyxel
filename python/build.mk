# MicroPython with Pyxel, as one object file for the firmware:
#   make -f build.mk MPY=.../micropython   (see ../build.sh)
TOP := $(MPY)
include $(TOP)/py/mkenv.mk
QSTR_DEFS = qstrdefsport.h
MICROPY_ROM_TEXT_COMPRESSION ?= 1
MICROPY_VFS_FAT = 1
# No part of micropython-lib is used; the build only looks for this folder.
MPY_LIB_DIR = $(CURDIR)/no-lib
FROZEN_MANIFEST ?= $(CURDIR)/manifest.py
include $(TOP)/py/py.mk
include $(TOP)/extmod/extmod.mk

MICROPY_USE_COMPILER_PLUGIN = none
CROSS_COMPILE = xtensa-esp32s3-elf-
INC += -I. -I$(TOP) -I$(BUILD) -Ipyxel -I../include
CFLAGS += $(INC) -Wall -Wno-unused-function -std=gnu99 -O2 -DNDEBUG -fsingle-precision-constant \
    -DESP_PLATFORM -mlongcalls -mtext-section-literals -fdata-sections -ffunction-sections -fno-common -fno-builtin-calloc -ffile-prefix-map=$(TOP)=micropython -ffile-prefix-map=$(CURDIR)=python
CSUPEROPT = -O2

SRC_C = port.c modboard.c modmore.c modvec.c modphys.c vfs_bridge.c \
    shared/runtime/pyexec.c shared/runtime/interrupt_char.c shared/runtime/stdout_helpers.c \
    shared/readline/readline.c shared/runtime/sys_stdio_mphal.c shared/timeutils/timeutils.c
SRC_S = setjmp.S
SRC_PYXEL = $(BUILD)/modpyxel.c $(BUILD)/modcube.c

OBJ += $(PY_O)
OBJ += $(addprefix $(BUILD)/, $(SRC_C:.c=.o)) $(SRC_PYXEL:.c=.o) $(BUILD)/setjmp.o
SRC_QSTR += $(SRC_C) $(SRC_PYXEL)

all: $(BUILD)/mpy.o

$(BUILD)/modcube.c: pyxel/modcube.c modtree.c | $(BUILD)/
	cat $^ > $@
$(BUILD)/mod%.c: pyxel/mod%.c | $(BUILD)/
	sed 's/^    bool ok;$$/    bool ok;\n    port_expect_screen(w, h);/; s/^#include "py\/mphal.h"$$/&\nvoid port_expect_screen(uint32_t w, uint32_t h);  \/\/ main.rs/' $< > $@
# These need more stack than there is in SRAM (port.c, modboard.c).
$(BUILD)/py/runtime.o: CFLAGS += -Dmp_compile=port_compile
$(BUILD)/modpyxel.o $(BUILD)/modcube.o: CFLAGS += -Dpyxel_c_load=port_l_load -Dpyxel_c_image_load=port_l_image_load \
    -Dpyxel_c_image_from_file=port_l_image_from_file -Dpyxel_c_cube_mesh_load=port_l_cube_mesh_load

$(BUILD)/modpyxel.o: $(BUILD)/modpyxel.c
	$(call compile_c)
$(BUILD)/modcube.o: $(BUILD)/modcube.c
	$(call compile_c)

$(BUILD)/mpy.o: $(OBJ) hot.txt
	$(ECHO) "LINK $@"
	$(Q)$(CC) -nostdlib -r -o $(BUILD)/all.o $(OBJ) $(LIB_EXT)
	$(Q)awk '{ print "--rename-section .text." $$1 "=.rwtext." $$1; print "--rename-section .literal." $$1 "=.rwtext.literal." $$1 }' hot.txt > $(BUILD)/hot.args  # into the SRAM
	$(Q)$(OBJCOPY) @$(BUILD)/hot.args --keep-global-symbol=mpy_main --keep-global-symbol=port_rescue --keep-global-symbol=port_c_init --keep-global-symbol=port_c_run --keep-global-symbol=mpy_open --keep-global-symbol=mpy_read \
	    --keep-global-symbol=mpy_write --keep-global-symbol=mpy_lseek --keep-global-symbol=mpy_close \
	    --keep-global-symbol=mpy_fstat --keep-global-symbol=mpy_stat $(BUILD)/all.o $@
	$(Q)$(SIZE) $@

include $(TOP)/py/mkrules.mk
