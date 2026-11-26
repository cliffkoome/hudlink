#include "inbox.h"

#include <freertos/FreeRTOS.h>
#include <freertos/queue.h>

namespace inbox {

static QueueHandle_t q;

void begin() { q = xQueueCreate(24, sizeof(Msg)); }

bool push(const uint8_t* data, size_t len) {
  if (!q || len == 0 || len > kMaxMsg) return false;
  Msg m;
  m.len = (uint8_t)len;
  memcpy(m.data, data, len);
  return xQueueSend(q, &m, 0) == pdTRUE;
}

bool pop(Msg& out) { return q && xQueueReceive(q, &out, 0) == pdTRUE; }

}  // namespace inbox
