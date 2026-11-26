#include "fake.h"

#include <math.h>

#include "hudproto.h"
#include "inbox.h"

namespace fake {

struct Def {
  const char* label;
  const char* unit;
  uint8_t decimals;
  float min, max, warn, crit;
  float period, lo, hi;  // sine drift
};

// Same layout as desktop/crates/sources/src/layout.rs Layout::default().
static const Def kDefs[hud::kSlots] = {
    {"FPS", "", 0, 0, 165, 60, 30, 17, 25, 165},
    {"1% low", "", 0, 0, 165, 50, 25, 17, 18, 120},
    {"GPU", "C", 0, 30, 95, 78, 86, 23, 55, 90},
    {"GPU", "W", 0, 0, 350, NAN, NAN, 11, 90, 320},
    {"GPU", "%", 0, 0, 100, NAN, NAN, 7, 60, 99},
    {"VRAM", "MB", 0, 0, 12288, NAN, NAN, 31, 3000, 11000},
    {"CPU", "C", 0, 30, 95, 80, 90, 19, 45, 93},
    {"CPU", "W", 0, 0, 200, NAN, NAN, 13, 35, 140},
    {"CPU", "%", 0, 0, 100, 90, 98, 5, 20, 99},
    {"RAM", "GB", 1, 0, 32, NAN, NAN, 41, 9, 21},
};

static size_t putF32(uint8_t* p, float f) {
  memcpy(p, &f, 4);  // ESP32 is little-endian, same as the wire format
  return 4;
}

static size_t putStr(uint8_t* p, const char* s) {
  size_t n = strlen(s);
  p[0] = (uint8_t)n;
  memcpy(p + 1, s, n);
  return n + 1;
}

void begin() {
  for (uint8_t i = 0; i < hud::kSlots; i++) {
    const Def& d = kDefs[i];
    uint8_t m[inbox::kMaxMsg];
    size_t o = 0;
    m[o++] = hud::kVersion;
    m[o++] = hud::kMsgSlotConfig;
    m[o++] = i;
    m[o++] = d.decimals;
    o += putF32(m + o, d.min);
    o += putF32(m + o, d.max);
    o += putF32(m + o, d.warn);
    o += putF32(m + o, d.crit);
    o += putStr(m + o, d.label);
    o += putStr(m + o, d.unit);
    inbox::push(m, o);
  }
}

void tick(uint32_t ms) {
  static uint32_t next = 0;
  static uint8_t seq = 0;
  if ((int32_t)(ms - next) < 0) return;
  next = ms + 250;

  float t = ms / 1000.0f;
  float fps = 0;
  uint8_t m[4 + 5 * hud::kSlots];
  size_t o = 0;
  m[o++] = hud::kVersion;
  m[o++] = hud::kMsgTelemetry;
  m[o++] = seq++;
  m[o++] = hud::kSlots;
  for (uint8_t i = 0; i < hud::kSlots; i++) {
    const Def& d = kDefs[i];
    float v = d.lo + (d.hi - d.lo) * (0.5f + 0.5f * sinf(t * 2 * PI / d.period));
    if (i == 0) fps = v;
    if (i == 1) v = fps * 0.72f;
    m[o++] = i;
    o += putF32(m + o, v);
  }
  inbox::push(m, o);
}

}  // namespace fake
