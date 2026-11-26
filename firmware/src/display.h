// Dashboard renderer, 320x240 landscape.
//
//  +----------------+----------------+
//  | slot 0 (hero)  |  sparkline of  |   96 px
//  | slot 1 (sub)   |  slot 0 + link |
//  +----+----+----+----+-------------+
//  | 2  | 3  | 4  | 5  |                 72 px
//  +----+----+----+----+
//  | 6  | 7  | 8  | 9  |                 72 px
//  +----+----+----+----+
//
// Every region renders into a small sprite and is pushed only when its content changes.
// A full-screen 16-bit sprite (150 KB) would not fit next to BLE on a board without PSRAM.
#pragma once
#include "hudproto.h"

namespace display {

enum class Link : uint8_t { Waiting, Live, Stale, Disconnected };

void begin();
// Call often (every ~30 ms). Clears st.valueDirty / st.configDirty once drawn.
void update(hud::State& st, Link link, const char* bleAddr);
// Append a sample to the sparkline. Call when a telemetry message updated slot 0.
void pushSample(float v);

}  // namespace display
