// Host-side tests for the protocol decoder:  pio test -e native
// Golden vectors are shared with desktop/crates/protocol (see docs/protocol.md).
#include <math.h>
#include <string.h>
#include <unity.h>

#include "hudproto.h"

using namespace hud;

static const uint8_t kTelemetry[] = {0x01, 0x01, 0x07, 0x02, 0x00, 0x00, 0x00, 0x10, 0x43, 0x02, 0x00, 0x00, 0xC0, 0x7F};
static const uint8_t kConfig[] = {0x01, 0x02, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC8, 0x42, 0x00,
                                  0x00, 0xA0, 0x42, 0x00, 0x00, 0xB4, 0x42, 0x03, 0x47, 0x50, 0x55, 0x01, 0x43};

void setUp() {}
void tearDown() {}

void test_golden_telemetry() {
  State st;
  TEST_ASSERT_EQUAL(Result::Ok, apply(st, kTelemetry, sizeof kTelemetry));
  TEST_ASSERT_EQUAL_UINT8(7, st.seq);
  TEST_ASSERT_EQUAL_FLOAT(144.0f, st.value[0]);
  TEST_ASSERT_TRUE(isnan(st.value[2]));
  TEST_ASSERT_EQUAL_HEX16((1u << 0) | (1u << 2), st.valueDirty);
}

void test_golden_config() {
  State st;
  TEST_ASSERT_EQUAL(Result::Ok, apply(st, kConfig, sizeof kConfig));
  const SlotConfig& c = st.cfg[2];
  TEST_ASSERT_TRUE(c.visible);
  TEST_ASSERT_EQUAL_STRING("GPU", c.label);
  TEST_ASSERT_EQUAL_STRING("C", c.unit);
  TEST_ASSERT_EQUAL_FLOAT(100.0f, c.max);
  TEST_ASSERT_EQUAL_FLOAT(90.0f, c.crit);
  TEST_ASSERT_TRUE(st.haveConfig);
}

void test_rejects_malformed_without_side_effects() {
  State st;
  TEST_ASSERT_EQUAL(Result::Malformed, apply(st, kTelemetry, sizeof kTelemetry - 1));
  uint8_t bad[sizeof kTelemetry];
  memcpy(bad, kTelemetry, sizeof bad);
  bad[9] = 10;  // second slot out of range: first entry must not be applied either
  TEST_ASSERT_EQUAL(Result::Malformed, apply(st, bad, sizeof bad));
  TEST_ASSERT_TRUE(isnan(st.value[0]));
  TEST_ASSERT_EQUAL(Result::Malformed, apply(st, kConfig, sizeof kConfig - 1));
  TEST_ASSERT_FALSE(st.haveConfig);
  const uint8_t v2[] = {0x02, 0x01, 0, 0};
  TEST_ASSERT_EQUAL(Result::Ignored, apply(st, v2, sizeof v2));
}

void test_levels_both_directions() {
  SlotConfig temp;
  temp.warn = 80; temp.crit = 90;
  TEST_ASSERT_EQUAL(Level::Ok, level(temp, 60));
  TEST_ASSERT_EQUAL(Level::Warn, level(temp, 85));
  TEST_ASSERT_EQUAL(Level::Crit, level(temp, 90));
  SlotConfig fps;
  fps.warn = 60; fps.crit = 30;
  TEST_ASSERT_EQUAL(Level::Ok, level(fps, 144));
  TEST_ASSERT_EQUAL(Level::Warn, level(fps, 45));
  TEST_ASSERT_EQUAL(Level::Crit, level(fps, 20));
  SlotConfig none;
  none.warn = NAN; none.crit = NAN;
  TEST_ASSERT_EQUAL(Level::None, level(none, 1));
  TEST_ASSERT_EQUAL(Level::None, level(temp, NAN));
}

void test_format_and_fraction() {
  SlotConfig c;
  char buf[12];
  c.decimals = 1;
  formatValue(buf, sizeof buf, c, 12.345f);
  TEST_ASSERT_EQUAL_STRING("12.3", buf);
  formatValue(buf, sizeof buf, c, NAN);
  TEST_ASSERT_EQUAL_STRING("--", buf);
  c.min = 0; c.max = 200;
  TEST_ASSERT_EQUAL_FLOAT(0.25f, fraction(c, 50));
  TEST_ASSERT_EQUAL_FLOAT(1.0f, fraction(c, 999));
  TEST_ASSERT_EQUAL_FLOAT(0.0f, fraction(c, NAN));
}

void test_non_ascii_label_is_sanitised() {
  // label "Å1" (C3 85 31), unit empty
  uint8_t m[] = {0x01, 0x02, 0x00, 0x00, 0, 0, 0, 0, 0, 0, 0x80, 0x3F, 0, 0, 0xC0, 0x7F, 0, 0, 0xC0, 0x7F, 0x03, 0xC3, 0x85, 0x31, 0x00};
  State st;
  TEST_ASSERT_EQUAL(Result::Ok, apply(st, m, sizeof m));
  TEST_ASSERT_EQUAL_STRING("?1", st.cfg[0].label);
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_golden_telemetry);
  RUN_TEST(test_golden_config);
  RUN_TEST(test_rejects_malformed_without_side_effects);
  RUN_TEST(test_levels_both_directions);
  RUN_TEST(test_format_and_fraction);
  RUN_TEST(test_non_ascii_label_is_sanitised);
  return UNITY_END();
}
