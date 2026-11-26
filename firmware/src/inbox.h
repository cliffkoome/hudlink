// Hand-off from the BLE host task (or the fake-data generator) to the render loop.
// Raw message bytes are queued and decoded on the loop task, so hud::State is only ever
// touched from one task.
#pragma once
#include <Arduino.h>

namespace inbox {

constexpr size_t kMaxMsg = 64;

struct Msg {
  uint8_t len;
  uint8_t data[kMaxMsg];
};

void begin();
// Safe to call from any task. Drops the message if it's too large or the queue is full.
bool push(const uint8_t* data, size_t len);
// Non-blocking. Returns false when empty.
bool pop(Msg& out);

}  // namespace inbox
