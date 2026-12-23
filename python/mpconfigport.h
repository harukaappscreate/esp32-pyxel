// MicroPython for Pyxel on the ESP32-S3: what is built in.
// Copyright (c) 2026 haruka_apps. MIT License.
#include <alloca.h>
#include <limits.h>
#include <setjmp.h>
#include <stdint.h>
#include <sys/types.h>
#ifndef SSIZE_MAX
#define SSIZE_MAX INT_MAX
#endif

#define MICROPY_CONFIG_ROM_LEVEL        (MICROPY_CONFIG_ROM_LEVEL_EXTRA_FEATURES)

// Floats fit into the object itself (30 bits). With them on the heap every
// calculation of a game would leave garbage there.
#define MICROPY_OBJ_REPR                (MICROPY_OBJ_REPR_C)
#define MICROPY_FLOAT_IMPL              (MICROPY_FLOAT_IMPL_FLOAT)
#define MICROPY_LONGINT_IMPL            (MICROPY_LONGINT_IMPL_MPZ)
#define MICROPY_NLR_SETJMP              (1)   // register windows
int port_setjmp(jmp_buf) __attribute__((returns_twice));  // setjmp.S
_Noreturn void port_longjmp(jmp_buf, int);
#undef setjmp
#undef longjmp
#define setjmp port_setjmp
#define longjmp port_longjmp
#define MICROPY_OPT_COMPUTED_GOTO       (1)
// (An index is every other number: 512 names.)
#define MICROPY_OPT_MAP_LOOKUP_CACHE_SIZE (1024)

#define MICROPY_ENABLE_GC               (1)
// When Python's memory is full, it gets another piece from the system.
#define MICROPY_GC_SPLIT_HEAP           (1)
#define MICROPY_GC_SPLIT_HEAP_AUTO      (1)
#define MICROPY_FLOAT_HIGH_QUALITY_HASH (1)  // else all numbers from 0 to 1 have the same one
#define MICROPY_ALLOC_VSTR_GROWTH_SHIFT (3)  // else long texts are copied over and over
#define MP_PLAT_ALLOC_HEAP(size)        port_heap_alloc(size)
#define MP_PLAT_FREE_HEAP(ptr)          free(ptr)
void *port_heap_alloc(size_t size);
void free(void *);
#define MICROPY_ENABLE_COMPILER         (1)
#define MICROPY_REPL_EVENT_DRIVEN       (0)
#define MICROPY_HELPER_REPL             (1)
#define MICROPY_ENABLE_EXTERNAL_IMPORT  (1)
#define MICROPY_PERSISTENT_CODE_LOAD    (1)
#define MICROPY_ALLOC_PATH_MAX          (256)
#define MICROPY_ENABLE_EMERGENCY_EXCEPTION_BUF (1)
#define MICROPY_ERROR_REPORTING         (MICROPY_ERROR_REPORTING_DETAILED)
#define MICROPY_ENABLE_SOURCE_LINE      (1)
#define MICROPY_STACK_CHECK_MARGIN      (1024)
#define MICROPY_USE_INTERNAL_ERRNO      (0)
#define MICROPY_USE_INTERNAL_PRINTF     (0)
#define MICROPY_KBD_EXCEPTION           (1)
#define MICROPY_ENABLE_SCHEDULER        (1)

// Files: the games in the firmware (ROMFS), and those on the USB drive (FAT).
#define MICROPY_VFS                     (1)
#define MICROPY_READER_VFS              (1)
#define MICROPY_VFS_ROM                 (1)
#define MICROPY_VFS_ROM_IOCTL           (0)
#define MICROPY_FATFS_ENABLE_LFN        (1)
#define MICROPY_FATFS_LFN_CODE_PAGE     437
#define MICROPY_FATFS_RPATH             (2)
#define MICROPY_FATFS_NORTC             (1)
#define MICROPY_STREAMS_POSIX_API       (1)

#define MICROPY_PY_BUILTINS_HELP        (0)
#define MICROPY_PY_SYS_PLATFORM         "esp32"
#define MICROPY_PY_SYS_EXC_INFO         (0)
#define MICROPY_PY_SYS_STDFILES         (1)
#define MICROPY_PY_SYS_STDIO_BUFFER     (1)
#define MICROPY_PY_OS                   (1)
#define MICROPY_PY_OS_STATVFS           (0)
#define MICROPY_PY_OS_SYNC              (0)
#define MICROPY_PY_OS_UNAME             (0)
#define MICROPY_PY_OS_SEP               (1)
#define MICROPY_PY_TIME                 (1)
#define MICROPY_PY_TIME_GMTIME_LOCALTIME_MKTIME (0)
#define MICROPY_PY_TIME_TIME_TIME_NS    (1)
#define MICROPY_PY_TIME_INCLUDEFILE     "modtime_port.h"
#define MICROPY_PY_MACHINE              (0)
#define MICROPY_PY_VFS                  (1)
#define MICROPY_PY_RANDOM_SEED_INIT_FUNC (port_random_seed())
#define MICROPY_PY_CRYPTOLIB            (0)
#define MICROPY_PY_HASHLIB              (0)
#define MICROPY_PY_RE_MATCH_GROUPS      (1)
#define MICROPY_PY_RE_MATCH_SPAN_START_END (1)
#define MICROPY_PY_SELECT               (0)
#define MICROPY_PY_ASYNCIO              (0)
#define MICROPY_PY_FRAMEBUF             (0)
#define MICROPY_PY_PLATFORM             (0)
#define MICROPY_PY_ONEWIRE              (0)
#define MICROPY_PY_WEBSOCKET            (0)
#define MICROPY_PY_UCTYPES              (0)

unsigned long port_random_seed(void);

typedef long mp_off_t;

#define MICROPY_HW_BOARD_NAME           "ESP32-S3 (Pyxel)"
#define MICROPY_HW_MCU_NAME             "ESP32-S3"

#define MP_STATE_PORT MP_STATE_VM
