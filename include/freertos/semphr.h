#pragma once
#include <pthread.h>
#include <stdlib.h>
static inline SemaphoreHandle_t xSemaphoreCreateRecursiveMutex(void) {
    pthread_mutexattr_t a; pthread_mutexattr_init(&a); pthread_mutexattr_settype(&a, PTHREAD_MUTEX_RECURSIVE);
    pthread_mutex_t *m = malloc(sizeof *m); pthread_mutex_init(m, &a); return m; }
#define xSemaphoreTakeRecursive(m, t) pthread_mutex_lock((pthread_mutex_t *)(m))
#define xSemaphoreGiveRecursive(m) pthread_mutex_unlock((pthread_mutex_t *)(m))
