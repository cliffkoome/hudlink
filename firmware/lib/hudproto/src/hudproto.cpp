#include "hudproto.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

namespace hud {

State::State() {
  for (auto& v : value) v = NAN;
}

static float readF32(const uint8_t* p) {
  // Wire format is little-endian, as are ESP32 and x86, but don't rely on host order.
  uint32_t u = (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
  float f;
  memcpy(&f, &u, sizeof f);
  return f;
}

static void copyStr(char* dst, size_t cap, const uint8_t* src, size_t n) {
  if (n > cap) n = cap;
  size_t o = 0;
  for (size_t i = 0; i < n; i++) {
    // The fonts are ASCII. Replace anything else with '?', skipping UTF-8 continuation bytes.
    uint8_t c = src[i];
    if ((c & 0xC0) == 0x80) continue;
    dst[o++] = (c >= 0x20 && c < 0x7F) ? (char)c : '?';
  }
  dst[o] = 0;
}

static Result applyTelemetry(State& st, const uint8_t* b, size_t len) {
  if (len < 4) return Result::Malformed;
  uint8_t n = b[3];
  if (n > kSlots || len != 4 + 5u * n) return Result::Malformed;
  for (uint8_t i = 0; i < n; i++)
    if (b[4 + 5 * i] >= kSlots) return Result::Malformed;
  st.seq = b[2];
  for (uint8_t i = 0; i < n; i++) {
    uint8_t slot = b[4 + 5 * i];
    st.value[slot] = readF32(b + 5 + 5 * i);
    st.valueDirty |= 1u << slot;
  }
  return Result::Ok;
}

static Result applySlotConfig(State& st, const uint8_t* b, size_t len) {
  if (len < 22) return Result::Malformed;
  uint8_t slot = b[2];
  if (slot >= kSlots) return Result::Malformed;
  size_t L = b[20];
  if (21 + L + 1 > len) return Result::Malformed;
  size_t U = b[21 + L];
  if (22 + L + U != len) return Result::Malformed;

  SlotConfig c;
  c.decimals = b[3] > 2 ? 2 : b[3];
  c.min = readF32(b + 4);
  c.max = readF32(b + 8);
  c.warn = readF32(b + 12);
  c.crit = readF32(b + 16);
  copyStr(c.label, kMaxLabel, b + 21, L);
  copyStr(c.unit, kMaxUnit, b + 22 + L, U);
  c.visible = c.label[0] != 0;
  st.cfg[slot] = c;
  st.configDirty |= 1u << slot;
  st.haveConfig = true;
  return Result::Ok;
}

Result apply(State& st, const uint8_t* buf, size_t len) {
  if (len < 2 || buf[0] != kVersion) return Result::Ignored;
  switch (buf[1]) {
    case kMsgTelemetry: return applyTelemetry(st, buf, len);
    case kMsgSlotConfig: return applySlotConfig(st, buf, len);
    default: return Result::Ignored;
  }
}

Level level(const SlotConfig& c, float v) {
  if (isnan(v) || isnan(c.warn) || isnan(c.crit)) return Level::None;
  if (c.warn <= c.crit) {  // higher is worse
    if (v >= c.crit) return Level::Crit;
    if (v >= c.warn) return Level::Warn;
  } else {  // lower is worse
    if (v <= c.crit) return Level::Crit;
    if (v <= c.warn) return Level::Warn;
  }
  return Level::Ok;
}

void formatValue(char* out, size_t n, const SlotConfig& c, float v) {
  if (isnan(v) || isinf(v)) {
    snprintf(out, n, "--");
    return;
  }
  snprintf(out, n, "%.*f", (int)c.decimals, (double)v);
}

float fraction(const SlotConfig& c, float v) {
  if (isnan(v) || !(c.max > c.min)) return 0;
  float f = (v - c.min) / (c.max - c.min);
  return f < 0 ? 0 : (f > 1 ? 1 : f);
}

}  // namespace hud
