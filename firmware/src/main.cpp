// HUDLink firmware: shows PC telemetry received over BLE on a 2.4" TFT.
//
// Tasks: the NimBLE host task receives writes and copies them into the inbox queue.
// The Arduino loop task decodes them into hud::State and redraws. Only the loop touches
// the state, so there are no locks.
#include <Arduino.h>

#include "display.h"
#include "hudproto.h"
#include "inbox.h"
#ifdef HUD_FAKE_DATA
#include "fake.h"
#else
#include "ble.h"
#endif

static hud::State state;
static uint32_t lastTelemetryMs = 0;
static uint32_t disconnectedSinceMs = 0;

constexpr uint32_t kStaleMs = 5000;        // no telemetry for this long: grey values out
constexpr uint32_t kForgetMs = 60000;      // disconnected this long: back to the waiting screen

static void drainInbox(uint32_t now) {
  inbox::Msg m;
  while (inbox::pop(m)) {
    uint16_t before = state.valueDirty;
    state.valueDirty = 0;
    hud::Result r = hud::apply(state, m.data, m.len);
    if (r == hud::Result::Malformed) log_w("malformed message (%u bytes)", m.len);
    if (state.valueDirty) lastTelemetryMs = now;
    if (state.valueDirty & 1) display::pushSample(state.value[0]);
    state.valueDirty |= before;
  }
}

static display::Link linkState(uint32_t now) {
#ifdef HUD_FAKE_DATA
  (void)now;
  return display::Link::Live;
#else
  if (!ble::connected()) {
    if (!disconnectedSinceMs) disconnectedSinceMs = now ? now : 1;
    if (state.haveConfig && now - disconnectedSinceMs > kForgetMs) {
      state = hud::State();  // forget the old session's layout and values
    }
    return display::Link::Disconnected;
  }
  disconnectedSinceMs = 0;
  return (now - lastTelemetryMs < kStaleMs) ? display::Link::Live : display::Link::Stale;
#endif
}

void setup() {
  Serial.begin(115200);
  inbox::begin();
  display::begin();
#ifdef HUD_FAKE_DATA
  fake::begin();
#else
  ble::begin();
#endif
  log_i("HUDLink ready, free heap %u", ESP.getFreeHeap());
}

void loop() {
  uint32_t now = millis();
#ifdef HUD_FAKE_DATA
  fake::tick(now);
  const char* addr = "fake data";
#else
  const char* addr = ble::address();
#endif
  drainInbox(now);
  display::update(state, linkState(now), addr);

  static uint32_t nextHeapLog = 0;
  if ((int32_t)(now - nextHeapLog) >= 0) {
    nextHeapLog = now + 30000;
    Serial.printf("[hud] heap free %u min %u\n", ESP.getFreeHeap(), ESP.getMinFreeHeap());
  }
  delay(15);
}
