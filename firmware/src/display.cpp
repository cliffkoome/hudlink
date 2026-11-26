#include "display.h"

#include <Arduino.h>
#include <string.h>

#include "lgfx_config.hpp"

// 1 or 3 = landscape (3 is 1 turned 180°). Set -D HUD_ROTATION=... in platformio.ini.
#ifndef HUD_ROTATION
#define HUD_ROTATION 3
#endif

namespace display {

using hud::Level;
using hud::SlotConfig;

static LGFX lcd;
static LGFX_Sprite tile(&lcd);
static LGFX_Sprite hero(&lcd);
static LGFX_Sprite spark(&lcd);

constexpr int W = 320, H = 240;
constexpr int TOP_H = 96, TILE_W = 80, TILE_H = 72;
constexpr int SPARK_N = 72;

// Palette (RGB565)
static uint16_t C_BG, C_PANEL, C_GRID, C_DIM, C_TEXT, C_OK, C_WARN, C_CRIT, C_ACCENT, C_STALE;

static float samples[SPARK_N];
static int sampleHead = 0, sampleCount = 0;
static bool sparkDirty = true;

// What's on screen now, so unchanged regions are skipped.
struct Drawn {
  char text[12];
  Level level;
  bool stale;
  bool valid;
};
static Drawn drawn[hud::kSlots];
static Link drawnLink = Link::Waiting;
static bool waitingShown = false;
static bool fullRedraw = true;

static uint16_t levelColor(Level l, bool stale) {
  if (stale) return C_STALE;
  switch (l) {
    case Level::Ok: return C_OK;
    case Level::Warn: return C_WARN;
    case Level::Crit: return C_CRIT;
    default: return C_ACCENT;
  }
}

void begin() {
  lcd.init();
  lcd.setRotation(HUD_ROTATION);
  lcd.setBrightness(255);
  C_BG = lcd.color565(0x0B, 0x0E, 0x14);
  C_PANEL = lcd.color565(0x13, 0x18, 0x21);
  C_GRID = lcd.color565(0x26, 0x2D, 0x3A);
  C_DIM = lcd.color565(0x8A, 0x93, 0xA6);
  C_TEXT = lcd.color565(0xE8, 0xEC, 0xF2);
  C_OK = lcd.color565(0x3D, 0xDC, 0x84);
  C_WARN = lcd.color565(0xFF, 0xB0, 0x20);
  C_CRIT = lcd.color565(0xFF, 0x4D, 0x4F);
  C_ACCENT = lcd.color565(0x4F, 0xC3, 0xF7);
  C_STALE = lcd.color565(0x5A, 0x61, 0x70);

  for (auto* s : {&tile, &hero, &spark}) s->setColorDepth(16);
  tile.createSprite(TILE_W, TILE_H);
  hero.createSprite(W / 2, TOP_H);
  spark.createSprite(W / 2, TOP_H);
  lcd.fillScreen(C_BG);
}

void pushSample(float v) {
  samples[sampleHead] = v;
  sampleHead = (sampleHead + 1) % SPARK_N;
  if (sampleCount < SPARK_N) sampleCount++;
  sparkDirty = true;
}

static void drawWaiting(const char* addr) {
  lcd.fillScreen(C_BG);
  lcd.setTextDatum(textdatum_t::middle_center);
  lcd.setTextColor(C_TEXT, C_BG);
  lcd.setFont(&fonts::FreeSansBold18pt7b);
  lcd.drawString("HUDLink", W / 2, H / 2 - 30);
  lcd.setFont(&fonts::Font2);
  lcd.setTextColor(C_DIM, C_BG);
  lcd.drawString("Waiting for PC over Bluetooth...", W / 2, H / 2 + 10);
  lcd.drawString(addr, W / 2, H / 2 + 32);
  lcd.setTextColor(C_STALE, C_BG);
  lcd.drawString("Run the HUDLink app or `hudctl fake`", W / 2, H - 20);
}

static void drawTile(int slot, const SlotConfig& c, float v, bool stale) {
  int col = (slot - 2) % 4, row = (slot - 2) / 4;
  tile.fillSprite(C_PANEL);
  tile.drawFastVLine(TILE_W - 1, 0, TILE_H, C_BG);  // gutter
  tile.drawFastHLine(0, TILE_H - 1, TILE_W, C_BG);
  if (c.visible) {
    Level lv = hud::level(c, v);
    uint16_t col565 = levelColor(lv, stale);
    tile.setFont(&fonts::Font2);
    tile.setTextColor(C_DIM);
    tile.setTextDatum(textdatum_t::top_left);
    tile.drawString(c.label, 6, 4);
    tile.setTextDatum(textdatum_t::top_right);
    tile.drawString(c.unit, TILE_W - 6, 4);

    char buf[12];
    hud::formatValue(buf, sizeof buf, c, v);
    tile.setTextColor(stale ? C_STALE : C_TEXT);
    tile.setTextDatum(textdatum_t::middle_center);
    tile.setFont(&fonts::FreeSansBold18pt7b);
    if (tile.textWidth(buf) > TILE_W - 8) tile.setFont(&fonts::FreeSansBold12pt7b);
    if (tile.textWidth(buf) > TILE_W - 8) tile.setFont(&fonts::Font2);
    tile.drawString(buf, TILE_W / 2, 38);

    // Scale bar: track + fill, coloured by threshold level.
    int bw = TILE_W - 12;
    tile.fillRoundRect(6, TILE_H - 11, bw, 4, 2, C_GRID);
    int fw = (int)(bw * hud::fraction(c, v) + 0.5f);
    if (fw > 0) tile.fillRoundRect(6, TILE_H - 11, fw, 4, 2, col565);
  }
  tile.pushSprite(col * TILE_W, TOP_H + row * TILE_H);
}

static void drawHero(const hud::State& st, bool stale) {
  const SlotConfig& c = st.cfg[0];
  const SlotConfig& sc = st.cfg[1];
  hero.fillSprite(C_BG);
  if (c.visible) {
    Level lv = hud::level(c, st.value[0]);
    hero.setFont(&fonts::Font2);
    hero.setTextColor(C_DIM);
    hero.setTextDatum(textdatum_t::top_left);
    hero.drawString(c.label, 10, 6);

    char buf[12];
    hud::formatValue(buf, sizeof buf, c, st.value[0]);
    hero.setFont(&fonts::Font7);  // 48 px seven-segment: digits, '.', '-'
    hero.setTextColor(levelColor(lv, stale));
    hero.setTextSize(hero.textWidth(buf) > W / 2 - 16 ? 0.75f : 1.0f);
    hero.drawString(buf, 8, 24);
    hero.setTextSize(1);
  }
  if (sc.visible) {
    char buf[12], line[32];
    hud::formatValue(buf, sizeof buf, sc, st.value[1]);
    snprintf(line, sizeof line, "%s  %s %s", sc.label, buf, sc.unit);
    hero.setFont(&fonts::Font2);
    hero.setTextDatum(textdatum_t::bottom_left);
    hero.setTextColor(stale ? C_STALE : levelColor(hud::level(sc, st.value[1]), false));
    hero.drawString(line, 10, TOP_H - 4);
  }
  hero.pushSprite(0, 0);
}

static void drawSpark(const SlotConfig& c, Link link) {
  const int x0 = 6, y0 = 22, w = W / 2 - 12, h = TOP_H - 30;
  spark.fillSprite(C_BG);

  // Link status, top right.
  const char* txt = "LIVE";
  uint16_t dot = C_OK;
  if (link == Link::Stale) txt = "STALE", dot = C_WARN;
  if (link == Link::Disconnected) txt = "NO PC", dot = C_CRIT;
  spark.setFont(&fonts::Font2);
  spark.setTextDatum(textdatum_t::top_right);
  spark.setTextColor(C_DIM);
  spark.drawString(txt, W / 2 - 8, 4);
  spark.fillCircle(W / 2 - 14 - spark.textWidth(txt), 11, 3, dot);

  spark.drawRect(x0, y0, w, h, C_GRID);
  if (c.visible && c.max > c.min) {
    auto yOf = [&](float v) {
      float f = hud::fraction(c, v);
      return y0 + h - 2 - (int)(f * (h - 4));
    };
    if (!isnan(c.warn)) {
      int yw = yOf(c.warn);
      for (int x = x0 + 2; x < x0 + w - 2; x += 4) spark.drawPixel(x, yw, C_WARN);
    }
    uint16_t line = link == Link::Live ? C_ACCENT : C_STALE;
    int prevX = -1, prevY = 0;
    for (int i = 0; i < sampleCount; i++) {
      float v = samples[(sampleHead - sampleCount + i + SPARK_N) % SPARK_N];
      if (isnan(v)) {
        prevX = -1;
        continue;
      }
      int x = x0 + w - 2 - (sampleCount - 1 - i) * (w - 4) / (SPARK_N - 1);
      int y = yOf(v);
      if (prevX >= 0) spark.drawLine(prevX, prevY, x, y, line);
      prevX = x, prevY = y;
    }
  }
  spark.pushSprite(W / 2, 0);
}

void update(hud::State& st, Link link, const char* bleAddr) {
  if (!st.haveConfig) {
    if (!waitingShown) {
      drawWaiting(bleAddr);
      waitingShown = true;
    }
    return;
  }
  if (waitingShown) {
    lcd.fillScreen(C_BG);
    waitingShown = false;
    fullRedraw = true;
  }

  bool stale = link != Link::Live;
  bool linkChanged = link != drawnLink || fullRedraw;
  drawnLink = link;

  // Hero + sub-value
  {
    char a[12], b[12];
    hud::formatValue(a, sizeof a, st.cfg[0], st.value[0]);
    hud::formatValue(b, sizeof b, st.cfg[1], st.value[1]);
    bool cfgChanged = st.configDirty & 0b11;
    bool changed = fullRedraw || linkChanged || cfgChanged || !drawn[0].valid || strcmp(a, drawn[0].text) ||
                   !drawn[1].valid || strcmp(b, drawn[1].text);
    if (changed) {
      drawHero(st, stale);
      strcpy(drawn[0].text, a);
      strcpy(drawn[1].text, b);
      drawn[0].valid = drawn[1].valid = true;
    }
  }

  if (sparkDirty || linkChanged || (st.configDirty & 1)) {
    drawSpark(st.cfg[0], link);
    sparkDirty = false;
  }

  for (int s = 2; s < hud::kSlots; s++) {
    char t[12];
    hud::formatValue(t, sizeof t, st.cfg[s], st.value[s]);
    Level lv = hud::level(st.cfg[s], st.value[s]);
    Drawn& d = drawn[s];
    bool changed = fullRedraw || (st.configDirty & (1u << s)) || !d.valid || d.stale != stale || d.level != lv ||
                   strcmp(d.text, t);
    if (changed) {
      drawTile(s, st.cfg[s], st.value[s], stale);
      strcpy(d.text, t);
      d.level = lv;
      d.stale = stale;
      d.valid = true;
    }
  }

  st.valueDirty = 0;
  st.configDirty = 0;
  fullRedraw = false;
}

}  // namespace display
