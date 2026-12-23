// setjmp and longjmp for MicroPython's exceptions, which it prepares with
// every call of a Python function. newlib's versions ask the system to write
// all registers to the stack each time; here, only longjmp does that.
//
// Copyright (c) 2026 haruka_apps. MIT License.

    .section .rwtext.port_setjmp, "ax"
    .align  4

// int port_setjmp(void *buf): keeps the caller's registers and place.
//
// There is no ENTRY: this runs in the registers of the caller, who has put
// the return address into a8 and `buf` into a10 (CALL8). It may change a8 to
// a15, and expects the result in a10.
    .global port_setjmp
    .type   port_setjmp, @function
port_setjmp:
    s32i    a0, a10, 0
    s32i    a1, a10, 4
    s32i    a2, a10, 8
    s32i    a3, a10, 12
    s32i    a4, a10, 16
    s32i    a5, a10, 20
    s32i    a6, a10, 24
    s32i    a7, a10, 28
    s32i    a8, a10, 32
    movi    a10, 0
.Lreturn:                           // to a8, whose upper two bits are not of the address
    slli    a8, a8, 2
    srli    a8, a8, 2
    movi    a9, 1
    slli    a9, a9, 30
    or      a8, a8, a9
    jx      a8
    .size   port_setjmp, . - port_setjmp

// void port_longjmp(void *buf, int): port_setjmp returns 1.
    .align  4
    .global port_longjmp
    .type   port_longjmp, @function
port_longjmp:
    entry   a1, 48
    mov     a9, a2
    movi    a2, 0
    syscall                         // all callers' registers to the stack (main.rs)
    rsil    a11, 3
    // Forget them all: the caller of the function that comes back to life gets
    // its registers from the stack when that returns.
    rsr     a4, WINDOWBASE
    ssl     a4
    movi    a5, 1
    sll     a5, a5
    wsr     a5, WINDOWSTART
    rsync
    l32i    a0, a9, 0
    l32i    a1, a9, 4
    l32i    a2, a9, 8
    l32i    a3, a9, 12
    l32i    a4, a9, 16
    l32i    a5, a9, 20
    l32i    a6, a9, 24
    l32i    a7, a9, 28
    l32i    a8, a9, 32
    wsr     a11, PS
    rsync
    movi    a10, 1
    j       .Lreturn
    .size   port_longjmp, . - port_longjmp
