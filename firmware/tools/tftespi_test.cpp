// Known-good library check: TFT_eSPI (as used by InstaScreen on this display) with HUDLink's
// pin map. Cycles full-screen colours and prints each one over serial.
//   pio run -e tftespi -t upload && pio device monitor
#include <Arduino.h>
#include <TFT_eSPI.h>
#ifdef HUD_TEST_BLE
#include <NimBLEDevice.h>
#endif

TFT_eSPI tft;

void setup() {
  Serial.begin(115200);
  delay(500);
  tft.init();
  tft.setRotation(1);
#ifdef HUD_TEST_BLE
  // Same radio load as the real firmware: advertise the HUDLink service.
  NimBLEDevice::init("HUDLink");
  NimBLEServer* srv = NimBLEDevice::createServer();
  srv->createService("b44e0001-3383-4e2a-9b90-f99763f00ce9");
  NimBLEDevice::getAdvertising()->addServiceUUID("b44e0001-3383-4e2a-9b90-f99763f00ce9");
  NimBLEDevice::getAdvertising()->start();
  Serial.println("BLE advertising");
#endif
  Serial.printf("TFT_eSPI init done, driver ID read: 0x%04X\n", tft.readcommand16(0xD3, 2));
}

void loop() {
  struct { uint16_t c; const char* n; } seq[] = {
      {TFT_RED, "RED"}, {TFT_GREEN, "GREEN"}, {TFT_BLUE, "BLUE"}, {TFT_BLACK, "BLACK"}};
  for (auto& s : seq) {
    Serial.printf("fill %s\n", s.n);
    tft.fillScreen(s.c);
    tft.setTextColor(TFT_WHITE, s.c);
    tft.drawString(String("HUDLink test: ") + s.n, 20, 20, 4);
    delay(2000);
  }
}
