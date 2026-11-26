// BLE peripheral: advertises the HUDLink service and forwards writes to the inbox.
#pragma once
#include <Arduino.h>

namespace ble {

void begin();
bool connected();
// "AA:BB:CC:DD:EE:FF", shown on the waiting screen so the right board can be picked.
const char* address();

}  // namespace ble
