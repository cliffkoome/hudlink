// LovyanGFX setup for the Uno-style 8-bit parallel TFT shield wired to a Lolin D32.
// Pins and panel type come from build flags in platformio.ini ([hud] section).
#pragma once

#define LGFX_USE_V1
#include <LovyanGFX.hpp>

#if defined(HUD_PANEL_ST7789)
using HudPanel = lgfx::Panel_ST7789;
#elif defined(HUD_PANEL_ILI9342)
using HudPanel = lgfx::Panel_ILI9342;
#else
using HudPanel = lgfx::Panel_ILI9341;
#endif

#ifndef HUD_LCD_HZ
#define HUD_LCD_HZ 16000000
#endif
#ifndef HUD_PANEL_INVERT
#define HUD_PANEL_INVERT 0
#endif
#ifndef HUD_PANEL_BGR
#define HUD_PANEL_BGR 0
#endif

class LGFX : public lgfx::LGFX_Device {
  HudPanel panel_;
  lgfx::Bus_Parallel8 bus_;

 public:
  LGFX() {
    {
      auto cfg = bus_.config();
      cfg.i2s_port = I2S_NUM_0;  // I2S0 drives the parallel bus
      // 16 MHz is fine over jumpers. If the panel shows stray lines, first check the
      // shield's 3V3 pin is NOT tied to the D32 (see docs/wiring.md), then try 8 MHz.
      cfg.freq_write = HUD_LCD_HZ;
      cfg.pin_wr = HUD_PIN_WR;
      cfg.pin_rd = HUD_PIN_RD;
      cfg.pin_rs = HUD_PIN_RS;
      cfg.pin_d0 = HUD_PIN_D0;
      cfg.pin_d1 = HUD_PIN_D1;
      cfg.pin_d2 = HUD_PIN_D2;
      cfg.pin_d3 = HUD_PIN_D3;
      cfg.pin_d4 = HUD_PIN_D4;
      cfg.pin_d5 = HUD_PIN_D5;
      cfg.pin_d6 = HUD_PIN_D6;
      cfg.pin_d7 = HUD_PIN_D7;
      bus_.config(cfg);
      panel_.setBus(&bus_);
    }
    {
      auto cfg = panel_.config();
      cfg.pin_cs = HUD_PIN_CS;
      cfg.pin_rst = HUD_PIN_RST;
      cfg.pin_busy = -1;
      cfg.panel_width = 240;
      cfg.panel_height = 320;
      cfg.offset_rotation = 0;
      cfg.readable = true;
      cfg.invert = HUD_PANEL_INVERT;
      cfg.rgb_order = HUD_PANEL_BGR;
      cfg.dlen_16bit = false;
      cfg.bus_shared = false;
      panel_.config(cfg);
    }
    setPanel(&panel_);
  }
};
