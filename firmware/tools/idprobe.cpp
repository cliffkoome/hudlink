// Identify the TFT controller on an 8-bit parallel Uno shield by bit-banging register reads.
// Flash with `pio run -e idprobe -t upload && pio device monitor`, then set the panel flag in
// platformio.ini from the verdict. Uses the same HUD_PIN_* flags as the firmware, so it also
// confirms the wiring: all-0x00 or all-0xFF reads usually mean a data or RD/WR/RS wire is off.
#include <Arduino.h>

static const int kData[8] = {HUD_PIN_D0, HUD_PIN_D1, HUD_PIN_D2, HUD_PIN_D3,
                             HUD_PIN_D4, HUD_PIN_D5, HUD_PIN_D6, HUD_PIN_D7};

static void busOutput() {
  for (int p : kData) pinMode(p, OUTPUT);
}
static void busInput() {
  for (int p : kData) pinMode(p, INPUT);
}

static void put8(uint8_t v) {
  for (int i = 0; i < 8; i++) digitalWrite(kData[i], (v >> i) & 1);
}

static uint8_t get8() {
  uint8_t v = 0;
  for (int i = 0; i < 8; i++) v |= digitalRead(kData[i]) << i;
  return v;
}

static void strobeWR() {
  digitalWrite(HUD_PIN_WR, LOW);
  delayMicroseconds(1);
  digitalWrite(HUD_PIN_WR, HIGH);
  delayMicroseconds(1);
}

static void writeCmd8(uint8_t c) {
  busOutput();
  digitalWrite(HUD_PIN_RS, LOW);
  put8(c);
  strobeWR();
  digitalWrite(HUD_PIN_RS, HIGH);
}

static uint8_t read8() {
  digitalWrite(HUD_PIN_RD, LOW);
  delayMicroseconds(2);
  uint8_t v = get8();
  digitalWrite(HUD_PIN_RD, HIGH);
  delayMicroseconds(1);
  return v;
}

// MIPI-style controllers (ILI9341, ST7789, ILI9486...): 8-bit command, then data reads.
static void readReg(uint8_t reg, uint8_t* out, int n) {
  digitalWrite(HUD_PIN_CS, LOW);
  writeCmd8(reg);
  busInput();
  for (int i = 0; i < n; i++) out[i] = read8();
  digitalWrite(HUD_PIN_CS, HIGH);
}

// Older controllers (ILI9325/9328, ST7781...): 16-bit register index, 16-bit data.
static uint16_t readReg16(uint16_t reg) {
  digitalWrite(HUD_PIN_CS, LOW);
  writeCmd8(reg >> 8);
  writeCmd8(reg & 0xFF);
  busInput();
  uint16_t v = read8() << 8;
  v |= read8();
  digitalWrite(HUD_PIN_CS, HIGH);
  return v;
}

static void dump(const char* name, const uint8_t* b, int n) {
  Serial.printf("  %-28s", name);
  for (int i = 0; i < n; i++) Serial.printf(" %02X", b[i]);
  Serial.println();
}

void setup() {
  Serial.begin(115200);
  delay(1500);
  for (int p : {HUD_PIN_CS, HUD_PIN_RS, HUD_PIN_WR, HUD_PIN_RD, HUD_PIN_RST}) {
    pinMode(p, OUTPUT);
    digitalWrite(p, HIGH);
  }
  digitalWrite(HUD_PIN_RST, LOW);
  delay(20);
  digitalWrite(HUD_PIN_RST, HIGH);
  delay(150);
}

void loop() {
  uint8_t d3[4], d04[4], ef[6], bf[6];
  readReg(0xD3, d3, 4);    // ILI9341/ILI9488/ILI9486: dummy, 00, 93, 41
  readReg(0x04, d04, 4);   // ST7789: dummy, 85, 85, 52  |  ILI9341 often 00 00 00
  readReg(0xEF, ef, 6);    // some ILI9327/9341 clones
  readReg(0xBF, bf, 6);    // ILI9481/R61581
  uint16_t r0 = readReg16(0x0000);  // ILI9325=9325, ST7781=7783, HX8347 differs

  Serial.println("\n=== HUDLink LCD ID probe ===");
  dump("0xD3 (ID4)", d3, 4);
  dump("0x04 (display ID)", d04, 4);
  dump("0xEF", ef, 6);
  dump("0xBF", bf, 6);
  Serial.printf("  %-28s %04X\n", "reg 0x0000 (16-bit)", r0);

  uint16_t id4 = (d3[2] << 8) | d3[3];
  const char* verdict = "unknown: send this output to get help";
  const char* flag = "";
  if (id4 == 0x9341) verdict = "ILI9341", flag = "-D HUD_PANEL_ILI9341=1";
  else if (id4 == 0x9342) verdict = "ILI9342", flag = "-D HUD_PANEL_ILI9342=1";
  else if (d04[1] == 0x85 && d04[3] == 0x52) verdict = "ST7789", flag = "-D HUD_PANEL_ST7789=1";
  else if (id4 == 0x9486 || id4 == 0x9488) verdict = "ILI9486/9488 (3.5\" class, needs a 480x320 layout)";
  else if (r0 == 0x9325 || r0 == 0x9328) verdict = "ILI9325/9328 (not supported by LovyanGFX: use MCUFRIEND_kbv)";
  else if (r0 == 0x7783) verdict = "ST7781 (not supported by LovyanGFX: use MCUFRIEND_kbv)";
  bool allSame = true;
  for (int i = 1; i < 4; i++) allSame &= d3[i] == d3[0] && d04[i] == d04[0];
  if (allSame && (d3[0] == 0x00 || d3[0] == 0xFF)) verdict = "no response: check wiring (D0-D7, RD, WR, RS, CS, 5V/3V3)";

  Serial.printf("  verdict: %s\n", verdict);
  if (*flag) Serial.printf("  set in platformio.ini [hud] panel = %s\n", flag);
  delay(5000);
}
