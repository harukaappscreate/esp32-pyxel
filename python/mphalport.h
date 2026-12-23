#include <stdint.h>
#include <stddef.h>
#include "shared/runtime/interrupt_char.h"
uint32_t pyxel_port_ticks_ms(void);
uint64_t port_now_us(void);
static inline mp_uint_t mp_hal_ticks_ms(void) { return pyxel_port_ticks_ms(); }
static inline mp_uint_t mp_hal_ticks_us(void) { return (mp_uint_t)port_now_us(); }
static inline mp_uint_t mp_hal_ticks_cpu(void) { uint32_t c; __asm__("rsr.ccount %0" : "=a"(c)); return c; }
