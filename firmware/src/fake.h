// On-device synthetic data (build env `fake`). Encodes real protocol messages and pushes
// them through the inbox, so the decoder and renderer run exactly as they do over BLE.
#pragma once
#include <Arduino.h>

namespace fake {

void begin();            // sends the slot configs
void tick(uint32_t ms);  // sends a telemetry frame when due (4 Hz)

}  // namespace fake
