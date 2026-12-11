#pragma once
// Hardware description of the Freenove ESP32-S3 2.8" display (FNK0104B).
// Pins taken from Freenove's own TFT_eSPI setup (FNK0104AB_2.8_240x320_ILI9341.h)
// and touch sketches (Sketch_11.1_Touch, Sketch_13.1_LVGL).

#define LGFX_USE_V1
#include <LovyanGFX.hpp>

namespace pins {
constexpr int LCD_MOSI = 11;
constexpr int LCD_SCLK = 12;
constexpr int LCD_MISO = 13;
constexpr int LCD_CS = 10;
constexpr int LCD_DC = 46;
constexpr int LCD_BL = 45;  // backlight, active high
constexpr int TP_SDA = 16;
constexpr int TP_SCL = 15;
constexpr int TP_INT = 17;
constexpr int TP_RST = 18;
constexpr int RGB_LED = 42;  // WS2812, kept dark
}  // namespace pins

// Flip these with -D flags if a panel batch shows swapped colours or a negative image.
#ifndef RB_PANEL_INVERT
#define RB_PANEL_INVERT true
#endif
#ifndef RB_PANEL_BGR
#define RB_PANEL_BGR false
#endif

class LGFX : public lgfx::LGFX_Device {
  lgfx::Panel_ILI9341 panel_;
  lgfx::Bus_SPI bus_;
  lgfx::Light_PWM light_;
  lgfx::Touch_FT5x06 touch_;

 public:
  LGFX() {
    {
      auto cfg = bus_.config();
      cfg.spi_host = SPI2_HOST;  // pins 10-13 are the FSPI IOMUX pins
      cfg.spi_mode = 0;
      cfg.freq_write = 40000000;
      cfg.freq_read = 16000000;
      cfg.spi_3wire = false;
      cfg.use_lock = true;
      cfg.dma_channel = SPI_DMA_CH_AUTO;
      cfg.pin_sclk = pins::LCD_SCLK;
      cfg.pin_mosi = pins::LCD_MOSI;
      cfg.pin_miso = pins::LCD_MISO;
      cfg.pin_dc = pins::LCD_DC;
      bus_.config(cfg);
      panel_.setBus(&bus_);
    }
    {
      auto cfg = panel_.config();
      cfg.pin_cs = pins::LCD_CS;
      cfg.pin_rst = -1;  // tied to the EN/RESET line
      cfg.pin_busy = -1;
      cfg.panel_width = 240;
      cfg.panel_height = 320;
      cfg.memory_width = 240;
      cfg.memory_height = 320;
      cfg.offset_x = 0;
      cfg.offset_y = 0;
      cfg.offset_rotation = 0;
      cfg.readable = false;
      cfg.invert = RB_PANEL_INVERT;
      cfg.rgb_order = RB_PANEL_BGR;
      cfg.dlen_16bit = false;
      cfg.bus_shared = false;
      panel_.config(cfg);
    }
    {
      auto cfg = light_.config();
      cfg.pin_bl = pins::LCD_BL;
      cfg.invert = false;
      cfg.freq = 12000;
      cfg.pwm_channel = 7;
      light_.config(cfg);
      panel_.setLight(&light_);
    }
    {
      auto cfg = touch_.config();
      cfg.x_min = 0;
      cfg.x_max = 239;
      cfg.y_min = 0;
      cfg.y_max = 319;
      // Leave INT unused: with it LovyanGFX only reads the FT6336U while INT is low,
      // which misses short taps whenever the controller is (still) in trigger mode
      // (INT only pulses). Polling over I2C costs ~1 ms per LVGL input read.
      cfg.pin_int = -1;
      cfg.pin_rst = pins::TP_RST;
      cfg.bus_shared = false;
      // The FT6336U's axes run opposite to the ILI9341's on this board: without the
      // 180 degree turn every touch lands mirrored on both axes, in every rotation.
      cfg.offset_rotation = 2;
      cfg.i2c_port = 1;
      cfg.i2c_addr = 0x38;
      cfg.pin_sda = pins::TP_SDA;
      cfg.pin_scl = pins::TP_SCL;
      cfg.freq = 400000;
      touch_.config(cfg);
      panel_.setTouch(&touch_);
    }
    setPanel(&panel_);
  }
};
