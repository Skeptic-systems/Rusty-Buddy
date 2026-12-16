// Rusty Buddy firmware: shows AI usage limits pushed by the desktop app over USB.
//
// The firmware itself is Rust (firmware/display: the user interface, the serial
// protocol, power and link state, the live bridge). This file is only the hardware
// layer around it: the panel and touch driver (LovyanGFX), the USB serial port, the
// settings in flash (Preferences) and memory. Rust calls these through `Host`.
//
// Protocol: newline-delimited JSON over the native USB serial port (any baud).
//   host -> device
//     {"t":"hello"}                                  -> device answers with its hello
//     {"t":"state","now":..,"tz":..,"providers":[..],"cost":{..}} usage snapshot (also a heartbeat)
//     {"t":"ping","now":..,"tz":..}                  heartbeat
//     {"t":"fuel","set":true,"err":"","place":..,"pet":"E5","r":5,"upd":..,
//      "s":[{"id":..,"n":"ARAL","a":"Hauptstr. 3","d":12,"o":true,"di":1659,"b":1789}],
//      "h":{"di":[48 x price],"b":[48 x price]}}     fuel prices (tenths of a cent, d in 100 m)
//     {"t":"map","id":..,"hx":..,"hy":..,"sx":..,"sy":..,"mpx":..,"r":"<lines>"} or {"t":"map","id":..,"err":..}
//                                                    station map: home and station in pixels, metres per
//                                                    100 px; lines: kind digit, then 4 chars per point, '.' between
//     {"t":"time","now":..,"tz":..,"c":[{"id":..,"n":"Acme","i":2,"o":3600,"d":900,"lb":[at,secs]}],
//      "run":{"c":..,"s":..} or null,"last":..}     time tracking: customers (o = open seconds, d = today,
//                                                    finished times only), the running timer, the last customer
//     {"t":"mirror","on":true}                       live bridge: send screen changes for the next 10 s
//     {"t":"tap","x":..,"y":..}                      a tap from the app's live view
//     {"t":"power","on":false}                       PC goes to sleep / shuts down
//     {"t":"cfg","bri":0-255,"timeout":s,"rot":0-3,"lang":"de","left":true,"dbg":true,"theme":"panda"}
//                                                    left: gauges show what is left (else what is used)
//                                                    theme: rusty|claude|codex|volt|synth|panda (restarts)
//                                                    dbg: touch debug overlay (not persisted)
//   device -> host
//     {"t":"hello","fw":"rusty-buddy","ver":"x.y.z","proto":1,...}
//     {"t":"refresh"}                                user tapped the refresh button
//     {"t":"map","id":..,"w":..,"h":..}              user opened a station: send its map
//     {"t":"time","do":"start","c":..} / {"t":"time","do":"stop"}   the Time app's big button
//     {"t":"fb","W":..,"H":..,"x":..,"y":..,"w":..,"h":..,"d":"<base64>"}
//                                                    live bridge: a changed band of the screen; d holds runs
//                                                    of (count u8, rgb565 u16 little endian)
//     {"t":"touch","x":..,"y":..,"rx":..,"ry":..}    finger down (only in touch debug mode)
//     {"t":"panic","msg":..}                         the firmware hit a bug and restarts

#include <Arduino.h>
#include <Preferences.h>
#include <esp_heap_caps.h>

#include "board.h"
#include "version.h"

static LGFX tft;
static Preferences prefs;

// Must match `Host` in firmware/display/firmware/src/lib.rs field by field.
struct Host {
  const char* version;
  int32_t protocol;
  uint32_t (*millis)();
  void (*delay)(uint32_t);
  uint32_t (*random)();
  void (*restart)();
  void* (*alloc)(size_t size, size_t align);
  void* (*alloc_dma)(size_t size);
  void* (*alloc_psram)(size_t size);
  void (*free)(void*);
  int32_t (*serial_read)(uint8_t* buf, int32_t cap);
  int32_t (*serial_write)(const uint8_t* p, int32_t n);
  bool (*serial_open)();
  void (*serial_flush)();
  void (*serial_tx_timeout)(uint32_t ms);
  bool (*usb_plugged)();
  void (*set_rotation)(int32_t r);
  int32_t (*width)();
  int32_t (*height)();
  void (*push)(int32_t x, int32_t y, int32_t w, int32_t h, const uint16_t* px);
  void (*brightness)(int32_t b);
  void (*panel_sleep)(bool sleep);
  bool (*touch)(int32_t* x, int32_t* y);
  int32_t (*touch_raw)(int32_t* x, int32_t* y);
  uint32_t (*pref_get)(const char* key, int32_t kind, uint32_t def);
  void (*pref_set)(const char* key, int32_t kind, uint32_t v);
};

extern "C" void rb_setup(const Host* host);
extern "C" void rb_loop();

enum PrefKind { PREF_U8 = 0, PREF_U32 = 1, PREF_BOOL = 2 };

static const Host HOST = {
    FW_VERSION,
    FW_PROTOCOL,
    []() -> uint32_t { return millis(); },
    [](uint32_t ms) { delay(ms); },
    []() -> uint32_t { return esp_random(); },
    []() { ESP.restart(); },
    [](size_t size, size_t align) -> void* {
      // malloc puts small blocks in internal RAM and big ones (fonts, the map) in PSRAM.
      if (align <= 4) return malloc(size ? size : 1);
      return heap_caps_aligned_alloc(align, size ? size : 1, MALLOC_CAP_DEFAULT);
    },
    [](size_t size) -> void* { return heap_caps_malloc(size, MALLOC_CAP_DMA | MALLOC_CAP_INTERNAL); },
    [](size_t size) -> void* { return heap_caps_malloc(size, MALLOC_CAP_SPIRAM); },
    [](void* p) { heap_caps_free(p); },
    [](uint8_t* buf, int32_t cap) -> int32_t {
      int n = Serial.available();
      if (n <= 0) return 0;
      return (int32_t)Serial.read(buf, min<int>(n, cap));
    },
    [](const uint8_t* p, int32_t n) -> int32_t { return (int32_t)Serial.write(p, n); },
    []() -> bool { return (bool)Serial; },
    []() { Serial.flush(); },
    [](uint32_t ms) { Serial.setTxTimeoutMs(ms); },
    []() -> bool { return Serial.isPlugged(); },
    [](int32_t r) { tft.setRotation(r); },
    []() -> int32_t { return tft.width(); },
    []() -> int32_t { return tft.height(); },
    [](int32_t x, int32_t y, int32_t w, int32_t h, const uint16_t* px) {
      tft.pushImage(x, y, w, h, (const lgfx::rgb565_t*)px);
    },
    [](int32_t b) { tft.setBrightness(b); },
    [](bool sleep) {
      if (sleep) {
        tft.sleep();
      } else {
        tft.wakeup();
      }
    },
    [](int32_t* x, int32_t* y) -> bool { return tft.getTouch(x, y) > 0; },
    [](int32_t* x, int32_t* y) -> int32_t {
      lgfx::touch_point_t raw;
      int n = tft.getTouchRaw(&raw, 1);
      *x = raw.x;
      *y = raw.y;
      return n;
    },
    [](const char* key, int32_t kind, uint32_t def) -> uint32_t {
      switch (kind) {
        case PREF_U8: return prefs.getUChar(key, def);
        case PREF_BOOL: return prefs.getBool(key, def != 0);
        default: return prefs.getUInt(key, def);
      }
    },
    [](const char* key, int32_t kind, uint32_t v) {
      switch (kind) {
        case PREF_U8: prefs.putUChar(key, v); break;
        case PREF_BOOL: prefs.putBool(key, v != 0); break;
        default: prefs.putUInt(key, v); break;
      }
    },
};

void setup() {
  Serial.setRxBufferSize(16384);
  Serial.setTxBufferSize(8192);  // live bridge bands
  Serial.begin(115200);
  Serial.setTxTimeoutMs(0);  // never stall the UI when no host is reading

  prefs.begin("rb", false);
  tft.init();
  tft.setBrightness(0);
  tft.fillScreen(TFT_BLACK);
  rb_setup(&HOST);
}

void loop() {
  rb_loop();
  delay(5);
}
