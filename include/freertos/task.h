#pragma once
#include <stdint.h>
typedef void *TaskHandle_t;
#define configMAX_PRIORITIES 25
#define pdPASS 1
void vTaskDelay(uint32_t t);
int xTaskCreatePinnedToCore(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio,
                            TaskHandle_t *h, int core);
void vTaskDelete(TaskHandle_t h);
