#include "ble.h"

#include <NimBLEDevice.h>

#include "inbox.h"

#ifndef HUD_FW_VERSION
#define HUD_FW_VERSION "dev"
#endif

namespace ble {

// Keep in sync with docs/protocol.md and desktop/crates/protocol.
static const char* kService = "b44e0001-3383-4e2a-9b90-f99763f00ce9";
static const char* kTelemetry = "b44e0002-3383-4e2a-9b90-f99763f00ce9";
static const char* kConfig = "b44e0003-3383-4e2a-9b90-f99763f00ce9";
static const char* kInfo = "b44e0004-3383-4e2a-9b90-f99763f00ce9";

static volatile bool g_connected = false;
static char g_addr[18] = "";

class ServerCallbacks : public NimBLEServerCallbacks {
  void onConnect(NimBLEServer* s, NimBLEConnInfo& info) override {
    g_connected = true;
    // 15-30 ms interval: plenty for 4 Hz telemetry, gentle on the radio.
    s->updateConnParams(info.getConnHandle(), 12, 24, 0, 400);
  }
  void onDisconnect(NimBLEServer*, NimBLEConnInfo&, int reason) override {
    g_connected = false;
    log_i("disconnected, reason %d", reason);
    NimBLEDevice::startAdvertising();
  }
  void onMTUChange(uint16_t mtu, NimBLEConnInfo&) override { log_i("MTU %u", mtu); }
};

class InboxWriter : public NimBLECharacteristicCallbacks {
  void onWrite(NimBLECharacteristic* c, NimBLEConnInfo&) override {
    // Runs on the NimBLE host task: copy the bytes out and let the loop decode them.
    NimBLEAttValue v = c->getValue();
    if (!inbox::push(v.data(), v.length())) log_w("inbox full or message too large (%u)", (unsigned)v.length());
  }
};

static ServerCallbacks serverCb;
static InboxWriter writerCb;

void begin() {
  NimBLEDevice::init("HUDLink");
  NimBLEDevice::setMTU(247);  // preferred MTU; the PC side negotiates it
  NimBLEDevice::setPower(3);  // dBm, plenty for a desk

  NimBLEServer* server = NimBLEDevice::createServer();
  server->setCallbacks(&serverCb);

  NimBLEService* svc = server->createService(kService);
  NimBLECharacteristic* tel = svc->createCharacteristic(kTelemetry, NIMBLE_PROPERTY::WRITE_NR | NIMBLE_PROPERTY::WRITE);
  NimBLECharacteristic* cfg = svc->createCharacteristic(kConfig, NIMBLE_PROPERTY::WRITE);
  NimBLECharacteristic* info = svc->createCharacteristic(kInfo, NIMBLE_PROPERTY::READ);
  tel->setCallbacks(&writerCb);
  cfg->setCallbacks(&writerCb);
  info->setValue("hudlink fw=" HUD_FW_VERSION " proto=1");

  NimBLEAdvertising* adv = NimBLEDevice::getAdvertising();
  adv->addServiceUUID(kService);
  adv->setName("HUDLink");
  adv->enableScanResponse(true);
  adv->start();

  snprintf(g_addr, sizeof g_addr, "%s", NimBLEDevice::getAddress().toString().c_str());
  for (char* p = g_addr; *p; p++) *p = toupper(*p);
  log_i("advertising as HUDLink %s", g_addr);
}

bool connected() { return g_connected; }
const char* address() { return g_addr; }

}  // namespace ble
