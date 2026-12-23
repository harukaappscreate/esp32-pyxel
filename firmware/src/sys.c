// What Pyxel's Rust standard library (made for ESP-IDF) and newlib expect
// from a system, for a program without one: no files, no processes, one
// thread on each of the two cores.
//
// Copyright (c) 2026 haruka_apps. MIT License.
#include <errno.h>
#include <math.h>
#include <reent.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>

// main.rs
uint64_t port_now_us(void);
void port_write(const char *text, uint32_t len);
_Noreturn void port_stop(const char *why);
uint32_t port_random(void);

static inline unsigned core(void) { unsigned id; __asm__("rsr.prid %0" : "=r"(id)); return id >> 13 & 1; }

// For functions that are called so often that they must not wait for the flash.
#define SRAM __attribute__((section(".rwtext.sys")))

// ---- memory (malloc and so on are in memory.rs)
void *calloc(size_t a, size_t b) {
    size_t n;
    if (__builtin_mul_overflow(a, b, &n)) return NULL;
    void *p = malloc(n);
    if (p) memset(p, 0, n);
    return p;
}
void *_malloc_r(struct _reent *r, size_t n) { return malloc(n); }
void _free_r(struct _reent *r, void *p) { free(p); }
void *_calloc_r(struct _reent *r, size_t a, size_t b) { return calloc(a, b); }
void *_realloc_r(struct _reent *r, void *p, size_t n) { return realloc(p, n); }
struct _reent *__getreent(void) { static struct _reent r[2]; return &r[core()]; }

// ---- process and files
void _exit(int c) { port_stop("exit"); }
void abort(void) { port_stop("abort"); }
int _write_r(struct _reent *r, int fd, const void *b, size_t n) { port_write(b, n); return n; }
ssize_t write(int fd, const void *b, size_t n) { port_write(b, n); return n; }

// The files of MicroPython (python/vfs_bridge.c), for Pyxel: below "/mp".
int mpy_open(const char *path, int flags, int mode);
ssize_t mpy_read(int fd, void *b, size_t n);
off_t mpy_lseek(int fd, off_t o, int w);
int mpy_close(int fd);
int mpy_fstat(int fd, struct stat *s);
int mpy_stat(const char *path, struct stat *s);
#define FIRST_FD 16
static const char *of_python(const char *p) { return !strncmp(p, "/mp/", 4) ? p + 3 : NULL; }
int open(const char *p, int f, ...) {
    p = of_python(p);
    if (!p) { errno = ENOENT; return -1; }
    int fd = mpy_open(p, f, 0);
    return fd < 0 ? fd : fd + FIRST_FD;
}
ssize_t read(int fd, void *b, size_t n) {
    if (fd < FIRST_FD) { errno = EBADF; return -1; }
    return mpy_read(fd - FIRST_FD, b, n);
}
int close(int fd) { return fd < FIRST_FD ? 0 : mpy_close(fd - FIRST_FD); }
off_t lseek(int fd, off_t o, int w) {
    if (fd < FIRST_FD) { errno = EBADF; return -1; }
    return mpy_lseek(fd - FIRST_FD, o, w);
}
int fstat(int fd, struct stat *s) {
    if (fd < FIRST_FD) { errno = EBADF; return -1; }
    return mpy_fstat(fd - FIRST_FD, s);
}
int stat(const char *p, struct stat *s) {
    p = of_python(p);
    if (!p) { errno = ENOENT; return -1; }
    return mpy_stat(p, s);
}
int lstat(const char *p, struct stat *s) { errno = ENOENT; return -1; }
int _close_r(struct _reent *r, int f) { return 0; }
int _fstat_r(struct _reent *r, int f, struct stat *s) { return -1; }
int _isatty_r(struct _reent *r, int f) { return 1; }
_off_t _lseek_r(struct _reent *r, int f, _off_t o, int w) { return -1; }
_ssize_t _read_r(struct _reent *r, int f, void *b, size_t n) { return -1; }
void *_sbrk_r(struct _reent *r, ptrdiff_t n) { return (void *)-1; }
int _kill_r(struct _reent *r, int a, int b) { return -1; }
int _getpid_r(struct _reent *r) { return 1; }
int _open_r(struct _reent *r, const char *p, int f, int m) { return -1; }
char *getenv(const char *n) { return NULL; }
int sched_yield(void) { return 0; }
long sysconf(int n) { return -1; }
uid_t getuid(void) { return 0; }
int getpwuid_r(uid_t u, void *p, char *b, size_t n, void **r) { *r = NULL; return ENOENT; }
char *realpath(const char *p, char *r) { return NULL; }
void *_Unwind_GetIP(void *c) { return 0; }
int _Unwind_Backtrace(void *f, void *a) { return 5; }
int __xpg_strerror_r(int e, char *b, size_t n) { snprintf(b, n, "error %d", e); return 0; }
void esp_fill_random(void *b, size_t n) {
    for (uint8_t *p = b; n--;) *p++ = port_random() >> 24;
}
int clock_gettime(clockid_t c, struct timespec *t) {
    uint64_t us = port_now_us();
    t->tv_sec = us / 1000000;
    t->tv_nsec = (uint32_t)(us % 1000000) * 1000;
    return 0;
}

// ---- arithmetic that the FPU can do, in SRAM. (No errno, and the sign of a
// zero may be lost.)
float __ieee754_sqrtf(float);  // libgcc: the FPU's own steps
SRAM float sqrtf(float x) { return x >= 0 ? __ieee754_sqrtf(x) : x == 0 ? x : NAN; }
static inline bool has_fraction(float x) { return __builtin_fabsf(x) < 8388608.0f; }
SRAM float roundf(float x) {
    if (!has_fraction(x)) return x;
    int i = (int)x;
    float rest = x - (float)i;
    return (float)(i + (rest >= 0.5f) - (rest <= -0.5f));
}
SRAM float floorf(float x) {
    if (!has_fraction(x)) return x;
    int i = (int)x;
    return (float)(i - ((float)i > x));
}
SRAM float ceilf(float x) {
    if (!has_fraction(x)) return x;
    int i = (int)x;
    return (float)(i + ((float)i < x));
}
float fmaximum_numf(float a, float b) { return isnan(a) ? b : isnan(b) ? a : a > b ? a : b; }

// ---- thread-local values: one thread per core
#define KEYS 48
static const void *keys[2][KEYS];
static unsigned nkeys = 1;
int pthread_key_create(unsigned *k, void (*d)(void *)) {
    if (nkeys == KEYS) port_stop("too many thread-local keys");
    *k = nkeys++;
    return 0;
}
int pthread_key_delete(unsigned k) { return 0; }
SRAM void *pthread_getspecific(unsigned k) { return (void *)keys[core()][k]; }
int pthread_setspecific(unsigned k, const void *v) { keys[core()][k] = v; return 0; }

// ---- locks: the word holds LOCKED or anything else (free)
#define LOCKED 0x4C4F434Bu
bool port_take(uint32_t *word, uint32_t locked);  // main.rs: atomic also in PSRAM
int pthread_mutex_init(void *m, void *a) { *(uint32_t *)m = 0; return 0; }
int pthread_mutex_destroy(void *m) { return 0; }
int pthread_mutex_trylock(void *m) { return port_take(m, LOCKED) ? 0 : EBUSY; }
void pyxel_port_breathe(void);
SRAM int pthread_mutex_lock(void *m) { while (!port_take(m, LOCKED)) pyxel_port_breathe(); return 0; }
SRAM int pthread_mutex_unlock(void *m) { __sync_synchronize(); *(volatile uint32_t *)m = 0; __sync_synchronize(); return 0; }
int pthread_mutexattr_init(void *a) { return 0; }
int pthread_mutexattr_destroy(void *a) { return 0; }
int pthread_mutexattr_settype(void *a, int t) { return 0; }
int pthread_cond_init(void *c, void *a) { return 0; }
int pthread_cond_destroy(void *c) { return 0; }
int pthread_cond_signal(void *c) { return 0; }
// Returns at once: a condition may always wake up without a reason.
int pthread_cond_wait(void *c, void *m) { pthread_mutex_unlock(m); return pthread_mutex_lock(m); }

// ---- the Tab5's settings, kept until power off
static struct { char key[12]; uint32_t v; } saved[8];
uint32_t tab5_board_get_u32(const char *k, uint32_t d) {
    for (int i = 0; i < 8; i++) if (saved[i].key[0] && !strcmp(saved[i].key, k)) return saved[i].v;
    return d;
}
void tab5_board_set_u32(const char *k, uint32_t v) {
    for (int i = 0; i < 8; i++)
        if (!saved[i].key[0] || !strcmp(saved[i].key, k)) {
            strlcpy(saved[i].key, k, sizeof saved[i].key);
            saved[i].v = v;
            return;
        }
}
