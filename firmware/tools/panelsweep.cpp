// Write-only panel diagnostic, for shields whose data bus can't be read back (one-way
// 74HC245 buffers), where idprobe can't identify the controller.
//
// 1. Wiring check: drives each bus pin high in turn and reports pins that read high on
//    their own (pulled up) or that follow another pin (shorted jumpers).
// 2. Init sweep: initialises the panel as each controller family, then fills it with
//    that family's colour. Watch the screen and match the colour:
//        RED   -> MIPI command set: ILI9341 / ST7789 / ILI9342 (LovyanGFX supported)
//        GREEN -> ILI9325 / ILI9328 / SPFD5408 / ST7781 family (16-bit registers)
//        BLUE  -> ILI9325 family again (shows RED instead on a BGR panel)
//
//   pio run -e panelsweep -t upload && pio device monitor
#include <Arduino.h>
#include <soc/gpio_struct.h>

static const int kData[8] = {HUD_PIN_D0, HUD_PIN_D1, HUD_PIN_D2, HUD_PIN_D3,
                             HUD_PIN_D4, HUD_PIN_D5, HUD_PIN_D6, HUD_PIN_D7};
static const int kCtrl[5] = {HUD_PIN_WR, HUD_PIN_RS, HUD_PIN_CS, HUD_PIN_RST, HUD_PIN_RD};
static const char* kCtrlName[5] = {"WR", "RS", "CS", "RST", "RD"};

// Data pins are all < 32, so the whole byte can be set with two register writes.
static uint32_t dataMask = 0;
static uint32_t lut[256];

static inline void put8(uint8_t v) {
  GPIO.out_w1tc = dataMask;
  GPIO.out_w1ts = lut[v];
}

// Deliberately slow (~1 us per strobe) so marginal level shifting or long jumpers can't
// be the reason nothing shows. A full-screen fill still takes well under a second.
static inline void wrStrobe() {
  delayMicroseconds(1);
  GPIO.out_w1tc = 1u << HUD_PIN_WR;
  delayMicroseconds(1);
  GPIO.out_w1ts = 1u << HUD_PIN_WR;
}

static void cmd8(uint8_t c) {
  digitalWrite(HUD_PIN_RS, LOW);
  put8(c);
  wrStrobe();
  digitalWrite(HUD_PIN_RS, HIGH);
}

static void data8(uint8_t d) {
  put8(d);
  wrStrobe();
}

static void reg16(uint16_t reg, uint16_t val) {
  digitalWrite(HUD_PIN_RS, LOW);
  put8(reg >> 8);
  wrStrobe();
  put8(reg & 0xFF);
  wrStrobe();
  digitalWrite(HUD_PIN_RS, HIGH);
  put8(val >> 8);
  wrStrobe();
  put8(val & 0xFF);
  wrStrobe();
}

static void hwReset() {
  digitalWrite(HUD_PIN_CS, HIGH);
  digitalWrite(HUD_PIN_RST, HIGH);
  delay(10);
  digitalWrite(HUD_PIN_RST, LOW);
  delay(20);
  digitalWrite(HUD_PIN_RST, HIGH);
  delay(150);
  digitalWrite(HUD_PIN_CS, LOW);
}

static void pixels(uint16_t color, uint32_t n) {
  uint8_t hi = color >> 8, lo = color & 0xFF;
  for (uint32_t i = 0; i < n; i++) {
    put8(hi);
    wrStrobe();
    put8(lo);
    wrStrobe();
  }
}

static void sweepMipi(uint16_t color) {
  hwReset();
  cmd8(0x01);  // software reset
  delay(150);
  cmd8(0x11);  // sleep out
  delay(150);
  cmd8(0x3A);  // 16-bit colour
  data8(0x55);
  cmd8(0x36);  // memory access control
  data8(0x48);
  cmd8(0x29);  // display on
  cmd8(0x2A);  // columns 0..239
  data8(0); data8(0); data8(0); data8(239);
  cmd8(0x2B);  // rows 0..319
  data8(0); data8(0); data8(1); data8(0x3F);
  cmd8(0x2C);
  pixels(color, 240UL * 320);
  digitalWrite(HUD_PIN_CS, HIGH);
}

static void sweepIli9325(uint16_t color) {
  hwReset();
  // Minimal ILI9325/SPFD5408 init, after Adafruit_TFTLCD's ILI932X table.
  static const uint16_t init[][2] = {
      {0x00E5, 0x8000}, {0x0000, 0x0001}, {0x0001, 0x0100}, {0x0002, 0x0700}, {0x0003, 0x1030},
      {0x0004, 0x0000}, {0x0008, 0x0202}, {0x0009, 0x0000}, {0x000A, 0x0000}, {0x000C, 0x0000},
      {0x000D, 0x0000}, {0x000F, 0x0000}, {0x0010, 0x0000}, {0x0011, 0x0007}, {0x0012, 0x0000},
      {0x0013, 0x0000}, {0xFFFF, 200},    {0x0010, 0x1690}, {0x0011, 0x0227}, {0xFFFF, 50},
      {0x0012, 0x001A}, {0xFFFF, 50},     {0x0013, 0x1800}, {0x0029, 0x002A}, {0xFFFF, 50},
      {0x0050, 0x0000}, {0x0051, 0x00EF}, {0x0052, 0x0000}, {0x0053, 0x013F}, {0x0060, 0xA700},
      {0x0061, 0x0001}, {0x006A, 0x0000}, {0x0090, 0x0010}, {0x0092, 0x0000}, {0x0007, 0x0133},
  };
  for (auto& r : init) {
    if (r[0] == 0xFFFF) delay(r[1]);
    else reg16(r[0], r[1]);
  }
  reg16(0x0020, 0);
  reg16(0x0021, 0);
  digitalWrite(HUD_PIN_RS, LOW);
  put8(0x00);
  wrStrobe();
  put8(0x22);  // GRAM write
  wrStrobe();
  digitalWrite(HUD_PIN_RS, HIGH);
  pixels(color, 240UL * 320);
  digitalWrite(HUD_PIN_CS, HIGH);
}

static void wiringCheck() {
  int all[13];
  const char* names[13];
  for (int i = 0; i < 8; i++) {
    all[i] = kData[i];
    static char buf[8][4];
    snprintf(buf[i], 4, "D%d", i);
    names[i] = buf[i];
  }
  for (int i = 0; i < 5; i++) all[8 + i] = kCtrl[i], names[8 + i] = kCtrlName[i];

  Serial.println("\n--- wiring check (GPIO pull-downs on, one pin driven high at a time) ---");
  for (int p : all) pinMode(p, INPUT_PULLDOWN);
  delay(5);
  bool baseline[13];
  for (int i = 0; i < 13; i++) {
    baseline[i] = digitalRead(all[i]);
    if (baseline[i]) Serial.printf("  %-3s (GPIO%d) reads HIGH undriven: pulled up on the shield (normal for RD/WR/CS/RST)\n", names[i], all[i]);
  }
  int shorts = 0;
  for (int i = 0; i < 13; i++) {
    pinMode(all[i], OUTPUT);
    digitalWrite(all[i], HIGH);
    delayMicroseconds(200);
    for (int j = 0; j < 13; j++) {
      if (j == i || baseline[j]) continue;
      if (digitalRead(all[j])) {
        Serial.printf("  SHORT? %s (GPIO%d) follows %s (GPIO%d)\n", names[j], all[j], names[i], all[i]);
        shorts++;
      }
    }
    pinMode(all[i], INPUT_PULLDOWN);
  }
  Serial.printf("  %s\n", shorts ? "check the jumpers listed above" : "no shorts between bus pins");
}

void setup() {
  Serial.begin(115200);
  delay(1000);
  wiringCheck();

  for (int i = 0; i < 8; i++) dataMask |= 1u << kData[i];
  for (int v = 0; v < 256; v++) {
    lut[v] = 0;
    for (int b = 0; b < 8; b++)
      if (v & (1 << b)) lut[v] |= 1u << kData[b];
  }
  for (int p : kData) pinMode(p, OUTPUT);
  for (int p : kCtrl) {
    pinMode(p, OUTPUT);
    digitalWrite(p, HIGH);
  }
}

void loop() {
  Serial.println("\n[sweep] RED   = MIPI (ILI9341/ST7789/ILI9342)");
  sweepMipi(0xF800);
  delay(5000);
  Serial.println("[sweep] GREEN = ILI9325/SPFD5408 family");
  sweepIli9325(0x07E0);
  delay(5000);
  Serial.println("[sweep] BLUE  = ILI9325 family again (red here instead = BGR panel)");
  sweepIli9325(0x001F);
  delay(5000);
}
