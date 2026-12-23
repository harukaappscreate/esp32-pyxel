// MicroPython for Pyxel on the ESP32-S3, without an operating system.
// Copyright (c) 2026 haruka_apps. MIT License.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "py/builtin.h"
#include "py/compile.h"
#include "py/gc.h"
#include "py/mperrno.h"
#include "py/mphal.h"
#include "py/runtime.h"
#include "shared/runtime/pyexec.h"
#include "extmod/vfs.h"
#include "extmod/vfs_rom.h"

// main.rs
void port_write(const char *text, uint32_t len);
_Noreturn void port_stop(const char *why);
uint32_t port_random(void);

unsigned long port_random_seed(void) { return port_random(); }

// ---- text in and out
int mp_hal_stdin_rx_chr(void) { for (;;) { mp_handle_pending(true); mp_hal_delay_ms(10); } }
mp_uint_t mp_hal_stdout_tx_strn(const char *s, size_t n) { port_write(s, n); return n; }
uintptr_t mp_hal_stdio_poll(uintptr_t flags) { return 0; }

void mp_hal_delay_ms(mp_uint_t ms) {
    uint64_t end = port_now_us() + (uint64_t)ms * 1000;
    while (port_now_us() < end) mp_handle_pending(true);
}
void mp_hal_delay_us(mp_uint_t us) {
    uint64_t end = port_now_us() + us;
    while (port_now_us() < end) {}
}
uint64_t mp_hal_time_ns(void) { return port_now_us() * 1000; }

void nlr_jump_fail(void *val) { port_stop("MicroPython: exception outside of nlr"); }

// ---- the large stack
// Decoding a picture or compiling a program needs up to about 50 KB of stack,
// more than there is in SRAM. Such calls get another stack, in PSRAM.
#define LARGE_STACK (112 * 1024)
static char *large_stack;   // its lowest address, or NULL
static char *sram_top;      // the stack in SRAM: its highest address
static char *sram_sp;       // while the large one is in use: where the other one ends now

// call_on(stack, f, arg): f(arg) with another stack. MOVSP takes the registers
// saved below the stack pointer along.
void call_on(void *top, void (*f)(void *), void *arg);
__asm__(
    ".section .text.call_on, \"ax\"\n"
    ".align 4\n"
    ".global call_on\n"
    ".type call_on, @function\n"
    "call_on:\n"
    "  entry a1, 48\n"
    "  mov a7, a1\n"
    "  mov a10, a4\n"
    "  movsp a1, a2\n"
    "  callx8 a3\n"
    "  movsp a1, a7\n"
    "  retw\n"
    ".size call_on, . - call_on\n"
    ".text\n");

// f(arg) must not leave by an exception.
void on_large_stack(void (*f)(void *), void *arg) {
    char *top = MP_STATE_THREAD(stack_top);
    size_t limit = MP_STATE_THREAD(stack_limit);
    if (sram_sp) {
        f(arg);  // is on it already
        return;
    }
    if (!large_stack) {
        large_stack = malloc(LARGE_STACK);
        if (!large_stack) port_stop("no memory for the large stack");
        memset(large_stack, 0xA5, LARGE_STACK);
    }
    volatile uint32_t here = 0;
    sram_sp = (char *)((uintptr_t)&here - 128);  // below the frame of call_on
    mp_cstack_init_with_top(large_stack + LARGE_STACK - 64, LARGE_STACK - 8 * 1024);
    call_on(large_stack + LARGE_STACK - 64, f, arg);
    sram_sp = NULL;
    MP_STATE_THREAD(stack_top) = top;
    MP_STATE_THREAD(stack_limit) = limit;
}
uint32_t port_large_stack_used(void) {
    if (!large_stack) return 0;
    char *p = large_stack;
    while (*p == 0xA5) p++;
    return large_stack + LARGE_STACK - p;
}

// The compiler (py/runtime.c calls this instead of mp_compile, see build.mk).
struct compile { mp_parse_tree_t *tree; qstr file; bool repl; mp_obj_t result, exception; };
static void compile(void *arg) {
    struct compile *c = arg;
    nlr_buf_t nlr;
    if (nlr_push(&nlr) == 0) {
        c->result = mp_compile(c->tree, c->file, c->repl);
        nlr_pop();
    } else {
        c->exception = MP_OBJ_FROM_PTR(nlr.ret_val);
    }
}
mp_obj_t port_compile(mp_parse_tree_t *tree, qstr file, bool repl) {
    struct compile c = { tree, file, repl, MP_OBJ_NULL, MP_OBJ_NULL };
    on_large_stack(compile, &c);
    if (c.exception != MP_OBJ_NULL) nlr_raise(c.exception);
    return c.result;
}

// ---- memory

static bool rescuing;  // see port_rescue
static void scan(void *from, void *to) {
    size_t n = ((char *)to - (char *)from) / sizeof(void *);
    if (rescuing) {
        gc_collect_root_inside((void **)from, n);
    } else {
        gc_collect_root((void **)from, n);
    }
}
// Called until all registers of the callers are on the stack: each level uses
// a part of the 64 registers.
static __attribute__((noinline)) void collect(volatile unsigned level) {
    if (level < 64 / 8) {
        collect(level + 1);
    } else {
        volatile uint32_t sp;
        __asm__("mov %0, a1" : "=a"(sp));
        if (sram_sp) {
            scan((void *)sp, large_stack + LARGE_STACK);
            scan(sram_sp, sram_top);
        } else {
            scan((void *)sp, sram_top);
        }
    }
}
uint32_t port_psram_free(void);
bool port_settled(void);
void gc_collect(void) {
    gc_collect_start();
    collect(0);
    gc_collect_end();
    // Seldom while there is plenty of memory: it takes as long as a picture.
    if (rescuing) return;
    if (port_psram_free() > 2560 * 1024 && port_settled()) gc_give_room(768 * 1024, 1024 * 1024);
    uint32_t rest = port_psram_free();
    MP_STATE_MEM(gc_alloc_threshold) = (rest > 1024 * 1024 ? 1024 : 256) * 1024 / MICROPY_BYTES_PER_GC_BLOCK;
}

// More memory for Python when it is full, but not all: the engine needs some
// for models and pictures.
#define ENGINE_RESERVE (512 * 1024)
void *port_try_malloc(size_t size);
size_t gc_get_max_new_split(void) {
    uint32_t n = port_psram_free();
    return n > ENGINE_RESERVE ? n - ENGINE_RESERVE : 0;
}
static bool python_runs;
void *port_heap_alloc(size_t size) {
    return port_try_malloc(size);  // Python can live with a null
}

// The engine gets no memory: collect Python's garbage, in the middle of what
// the engine does. (What belongs to the engine is let go of later, see
// modmore.c.) True if it is worth trying again.
bool port_rescue(void) {
    uint32_t core;
    __asm__("rsr.prid %0" : "=a"(core));
    if ((core >> 13 & 1) || !python_runs || rescuing || gc_is_locked()) return false;
    uint32_t before = port_psram_free();
    rescuing = true;
    gc_collect();
    rescuing = false;
    return port_psram_free() > before;
}
bool port_is_rescuing(void) { return rescuing; }

// ---- the games in the firmware: a ROMFS image, mounted as /rom
extern const uint8_t port_romfs[];
extern const uint32_t port_romfs_size;
static void mount_games(void) {
    nlr_buf_t nlr;
    if (nlr_push(&nlr) == 0) {
        mp_obj_t image = mp_obj_new_memoryview('B', port_romfs_size, (void *)port_romfs);
        mp_obj_t vfs = mp_call_function_1(MP_OBJ_FROM_PTR(&mp_type_vfs_rom), image);
        mp_call_function_2(MP_OBJ_FROM_PTR(&mp_vfs_mount_obj), vfs, MP_OBJ_NEW_QSTR(MP_QSTR__slash_rom));
        nlr_pop();
    } else {
        mp_obj_print_exception(&mp_plat_print, MP_OBJ_FROM_PTR(nlr.ret_val));
    }
}

// Look for garbage for the first time after this many bytes (see gc_collect).
#define GC_AFTER (256 * 1024)

static void nothing(void *arg) {}

// ---- start: does not return
void mpy_main(void *heap, uint32_t heap_size, uint32_t stack_size) {
    volatile int here;
    for (;;) {
        sram_top = (char *)&here;
        mp_cstack_init_with_top(sram_top, stack_size);
        on_large_stack(nothing, NULL);  // so that it does not lie in the middle later
        gc_init(heap, (char *)heap + heap_size);
        MP_STATE_MEM(gc_alloc_threshold) = GC_AFTER / MICROPY_BYTES_PER_GC_BLOCK;
        mp_init();
        python_runs = true;
        mount_games();
        int r = pyexec_frozen_module("launcher.py", false);
        mp_printf(&mp_plat_print, "launcher ended (%d), starting again\n", r);
        python_runs = false;
        gc_sweep_all();
        mp_deinit();
        mp_hal_delay_ms(1000);
    }
}
