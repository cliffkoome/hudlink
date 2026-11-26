// HUDLink protocol v1 decoder (see docs/protocol.md). Platform-independent: no Arduino
// headers, so it builds in the native unit-test env too.
#pragma once
#include <math.h>
#include <stddef.h>
#include <stdint.h>

namespace hud {

constexpr uint8_t kVersion = 1;
constexpr uint8_t kSlots = 10;
constexpr uint8_t kMaxLabel = 12;
constexpr uint8_t kMaxUnit = 6;
constexpr uint8_t kMsgTelemetry = 0x01;
constexpr uint8_t kMsgSlotConfig = 0x02;

struct SlotConfig {
  bool visible = false;
  uint8_t decimals = 0;
  float min = 0, max = 100;
  float warn = NAN, crit = NAN;  // NaN = no threshold
  char label[kMaxLabel + 1] = {0};
  char unit[kMaxUnit + 1] = {0};
};

enum class Level : uint8_t { None, Ok, Warn, Crit };

enum class Result : uint8_t { Ok, Ignored, Malformed };

// Decoded state. The display renders straight from this.
struct State {
  SlotConfig cfg[kSlots];
  float value[kSlots];
  uint8_t seq = 0;
  // Bitmasks of slots touched by the last apply() call, so the renderer redraws only those.
  uint16_t valueDirty = 0;
  uint16_t configDirty = 0;
  bool haveConfig = false;
  State();
};

// Decode one message and apply it to `st`. A message is validated in full before
// anything is written, so a malformed write never leaves half-applied state.
Result apply(State& st, const uint8_t* buf, size_t len);

// Colour level for `v` under the slot's thresholds. If warn <= crit, higher is worse;
// otherwise lower is worse.
Level level(const SlotConfig& c, float v);

// `v` with c.decimals decimals, or "--" for NaN. Writes at most n bytes, including the NUL.
void formatValue(char* out, size_t n, const SlotConfig& c, float v);

// Position of v within [min, max], clamped to 0..1. Returns 0 for NaN.
float fraction(const SlotConfig& c, float v);

}  // namespace hud
